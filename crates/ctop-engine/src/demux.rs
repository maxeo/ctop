//! Le intestazioni binarie dei log di Docker per i container senza TTY (REQ-82): ogni blocco comincia con 8 byte
//! (flusso, tre zeri, lunghezza a 32 bit big-endian) seguiti dal testo. Il separatore si legge come flusso di
//! byte, così una lunghezza che vale 10 (`\n`) o 32 (spazio) non si confonde con il testo. Lo usa il connettore
//! Docker nella fase 5.

/// Toglie le intestazioni da un flusso di byte che arriva a pezzi; il testo esce in ordine.
#[derive(Debug, Default)]
pub struct Demux {
    header: Vec<u8>,
    remaining: usize,
}

impl Demux {
    pub fn new() -> Self {
        Self::default()
    }

    /// Passa un pezzo del flusso e restituisce il testo che contiene.
    pub fn feed(&mut self, mut data: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(data.len());
        while !data.is_empty() {
            if self.remaining > 0 {
                let n = self.remaining.min(data.len());
                out.extend_from_slice(&data[..n]);
                self.remaining -= n;
                data = &data[n..];
                continue;
            }
            let need = 8 - self.header.len();
            let n = need.min(data.len());
            self.header.extend_from_slice(&data[..n]);
            data = &data[n..];
            if self.header.len() == 8 {
                let h = &self.header;
                self.remaining = u32::from_be_bytes([h[4], h[5], h[6], h[7]]) as usize;
                self.header.clear();
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(stream: u8, text: &[u8]) -> Vec<u8> {
        let mut f = vec![stream, 0, 0, 0];
        f.extend_from_slice(&(text.len() as u32).to_be_bytes());
        f.extend_from_slice(text);
        f
    }

    #[test]
    fn req_82_headers_never_reach_the_text_even_for_10_and_32_byte_lines() {
        let a = b"123456789\n"; // 10 byte: la lunghezza vale \n
        let b = b"0123456789012345678901234567890\n"; // 32 byte: la lunghezza vale uno spazio
        let mut stream = frame(1, a);
        stream.extend(frame(2, b));
        let mut d = Demux::new();
        let mut out = Vec::new();
        for chunk in stream.chunks(3) {
            out.extend(d.feed(chunk));
        }
        let mut expected = a.to_vec();
        expected.extend_from_slice(b);
        assert_eq!(out, expected);
    }
}
