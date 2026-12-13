//! Il corpo di una risposta HTTP: lunghezza nota, `Transfer-Encoding: chunked` o fino alla chiusura. Lo stato
//! della decodifica sta nella struttura, così una lettura scaduta (flussi di eventi, statistiche e log) si
//! riprende senza perdere byte.

use std::io::{self, Read};

use super::Conn;

#[derive(Debug)]
enum Kind {
    /// Byte che restano.
    Length(u64),
    /// Decodifica a blocchi.
    Chunked(Chunk),
    /// Fino alla chiusura della connessione.
    Eof,
}

#[derive(Debug)]
enum Chunk {
    /// Riga della lunghezza, letta finora.
    Size(String),
    /// Byte che restano nel blocco.
    Data(u64),
    /// `\r\n` dopo il blocco.
    DataEnd(u8),
    Done,
}

/// Il corpo, da leggere con `Read`.
pub struct Body {
    conn: Box<dyn Conn>,
    buf: Vec<u8>,
    pos: usize,
    kind: Kind,
}

impl Body {
    pub(super) fn length(conn: Box<dyn Conn>, rest: Vec<u8>, n: u64) -> Self {
        Body { conn, buf: rest, pos: 0, kind: Kind::Length(n) }
    }

    pub(super) fn chunked(conn: Box<dyn Conn>, rest: Vec<u8>) -> Self {
        Body { conn, buf: rest, pos: 0, kind: Kind::Chunked(Chunk::Size(String::new())) }
    }

    pub(super) fn eof(conn: Box<dyn Conn>, rest: Vec<u8>) -> Self {
        Body { conn, buf: rest, pos: 0, kind: Kind::Eof }
    }

    /// La connessione con i byte già letti e non ancora consumati (hijack dell'exec, REQ-153).
    pub fn into_conn(self) -> (Box<dyn Conn>, Vec<u8>) {
        (self.conn, self.buf[self.pos..].to_vec())
    }

    /// Cambia l'attesa massima delle letture successive.
    pub fn set_read_timeout(&mut self, t: Option<std::time::Duration>) -> io::Result<()> {
        self.conn.set_read_timeout(t)
    }

    /// Riempie il buffer se è vuoto; `Ok(false)` a fine connessione.
    fn fill(&mut self) -> io::Result<bool> {
        if self.pos < self.buf.len() {
            return Ok(true);
        }
        self.buf.resize(16 * 1024, 0);
        self.pos = 0;
        match self.conn.read(&mut self.buf) {
            Ok(n) => {
                self.buf.truncate(n);
                Ok(n > 0)
            }
            Err(e) => {
                self.buf.clear();
                Err(e)
            }
        }
    }

    /// Copia fino a `max` byte del buffer in `out`.
    fn take(&mut self, out: &mut [u8], max: u64) -> usize {
        let avail = self.buf.len() - self.pos;
        let n = avail.min(out.len()).min(usize::try_from(max).unwrap_or(usize::MAX));
        out[..n].copy_from_slice(&self.buf[self.pos..self.pos + n]);
        self.pos += n;
        n
    }

    fn next_byte(&mut self) -> io::Result<Option<u8>> {
        if !self.fill()? {
            return Ok(None);
        }
        let b = self.buf[self.pos];
        self.pos += 1;
        Ok(Some(b))
    }
}

fn eof_in_chunk() -> io::Error {
    io::Error::new(io::ErrorKind::UnexpectedEof, "unexpected EOF in chunked body")
}

impl Read for Body {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        loop {
            match &mut self.kind {
                Kind::Length(0) => return Ok(0),
                Kind::Length(left) => {
                    let left = *left;
                    if !self.fill()? {
                        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "unexpected EOF in body"));
                    }
                    let n = self.take(out, left);
                    self.kind = Kind::Length(left - n as u64);
                    return Ok(n);
                }
                Kind::Eof => {
                    if !self.fill()? {
                        return Ok(0);
                    }
                    return Ok(self.take(out, u64::MAX));
                }
                Kind::Chunked(Chunk::Done) => return Ok(0),
                Kind::Chunked(Chunk::Size(_)) => {
                    let b = self.next_byte()?.ok_or_else(eof_in_chunk)?;
                    let Kind::Chunked(Chunk::Size(acc)) = &mut self.kind else { unreachable!() };
                    if b != b'\n' {
                        acc.push(b as char);
                        continue;
                    }
                    let hex = acc.trim().split(';').next().unwrap_or("").trim().to_string();
                    let size = u64::from_str_radix(&hex, 16)
                        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, format!("bad chunk size {hex:?}")))?;
                    self.kind = Kind::Chunked(if size == 0 { Chunk::Done } else { Chunk::Data(size) });
                }
                Kind::Chunked(Chunk::Data(left)) => {
                    let left = *left;
                    if !self.fill()? {
                        return Err(eof_in_chunk());
                    }
                    let n = self.take(out, left);
                    let rest = left - n as u64;
                    self.kind = Kind::Chunked(if rest == 0 { Chunk::DataEnd(0) } else { Chunk::Data(rest) });
                    return Ok(n);
                }
                Kind::Chunked(Chunk::DataEnd(seen)) => {
                    let seen = *seen;
                    let b = self.next_byte()?.ok_or_else(eof_in_chunk)?;
                    self.kind = Kind::Chunked(if b == b'\n' || seen >= 1 {
                        Chunk::Size(String::new())
                    } else {
                        Chunk::DataEnd(seen + 1)
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Conn, read_head};
    use std::io::{self, Read, Write};
    use std::time::Duration;

    /// Una connessione che restituisce i byte dati a pezzi, con una lettura scaduta tra un pezzo e l'altro.
    struct Pieces(Vec<Vec<u8>>, bool);

    impl Read for Pieces {
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            self.1 = !self.1;
            if self.1 {
                return Err(io::Error::new(io::ErrorKind::TimedOut, "timeout"));
            }
            if self.0.is_empty() {
                return Ok(0);
            }
            let p = self.0.remove(0);
            out[..p.len()].copy_from_slice(&p);
            Ok(p.len())
        }
    }
    impl Write for Pieces {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            Ok(b.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    impl Conn for Pieces {
        fn set_read_timeout(&mut self, _: Option<Duration>) -> io::Result<()> {
            Ok(())
        }
    }

    fn read_retrying(r: &mut impl Read) -> Vec<u8> {
        let mut out = Vec::new();
        let mut buf = [0u8; 3];
        loop {
            match r.read(&mut buf) {
                Ok(0) => return out,
                Ok(n) => out.extend_from_slice(&buf[..n]),
                Err(e) if super::super::is_timeout(&e) => {}
                Err(e) => panic!("{e}"),
            }
        }
    }

    #[test]
    fn req_206_chunked_body_survives_timeouts_between_pieces() {
        let raw = b"5\r\nhello\r\n7\r\n, world\r\n0\r\n\r\n";
        let pieces: Vec<Vec<u8>> = raw.chunks(4).map(<[u8]>::to_vec).collect();
        let mut body = super::Body::chunked(Box::new(Pieces(pieces, false)), Vec::new());
        assert_eq!(read_retrying(&mut body), b"hello, world");
    }

    #[test]
    fn req_206_head_and_length_body() {
        let raw = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nApi-Version: 1.47\r\n\r\nOKtrailing".to_vec();
        let r = read_head(Box::new(Pieces(vec![raw], true)), false).unwrap();
        assert_eq!(r.status, 200);
        assert_eq!(r.header("api-version"), Some("1.47"));
        assert_eq!(r.text().unwrap(), "OK");
    }
}
