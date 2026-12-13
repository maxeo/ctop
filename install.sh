#!/bin/sh
# Install or update ctop-rs from GitHub releases.
#
#   curl -fsSL https://raw.githubusercontent.com/maxeo/ctop-rs/main/install.sh | sh
#   curl -fsSL https://raw.githubusercontent.com/maxeo/ctop-rs/main/install.sh | sh -s -- --version 0.8.9 --dir ~/.local/bin
#
# POSIX sh; needs curl or wget. Works on Linux (amd64, arm64, armv6/armv7) and macOS.
# Docker is not needed: ctop-rs also works with Podman alone, and needs neither the docker nor the podman
# command.
set -eu

REPO="maxeo/ctop-rs"
PROG="ctop-rs"
VERSION=""
DIR=""
ARCH=""
UNINSTALL=0
VERIFY=1

usage() {
	cat <<EOF
Usage: install.sh [options]

  -v, --version X   install version X (e.g. 0.8.9); default: latest release
  -d, --dir DIR     install into DIR; default: where $PROG already is,
                    otherwise /usr/local/bin
  -a, --arch ARCH   amd64, arm64 or arm; default: detected from uname -m
  -r, --repo O/N    GitHub repository; default: $REPO
      --no-verify   skip the sha256 check against sha256sums.txt
      --uninstall   remove $PROG from DIR (or from where it is found)
  -h, --help        show this help

sudo is used only when DIR is not writable by the current user.
EOF
}

die() {
	echo "install.sh: $*" >&2
	exit 1
}

while [ $# -gt 0 ]; do
	case "$1" in
	-v | --version) VERSION="${2:?--version needs a value}"; shift 2 ;;
	-d | --dir) DIR="${2:?--dir needs a value}"; shift 2 ;;
	-a | --arch) ARCH="${2:?--arch needs a value}"; shift 2 ;;
	-r | --repo) REPO="${2:?--repo needs a value}"; shift 2 ;;
	--no-verify) VERIFY=0; shift ;;
	--uninstall) UNINSTALL=1; shift ;;
	-h | --help) usage; exit 0 ;;
	*) usage >&2; die "unknown option: $1" ;;
	esac
done

# --- helpers ----------------------------------------------------------------

if command -v curl >/dev/null 2>&1; then
	# time limits so a blocked network fails with a message instead of hanging
	fetch() { curl -fsSL --connect-timeout 15 --max-time 60 --retry 2 "$1"; }
	download() { curl -fL --connect-timeout 15 --speed-limit 1024 --speed-time 30 --retry 2 --progress-bar -o "$2" "$1"; }
elif command -v wget >/dev/null 2>&1; then
	fetch() { wget -qO- --timeout=15 --tries=3 "$1"; }
	download() { wget -q --timeout=15 --tries=3 --show-progress -O "$2" "$1" 2>/dev/null || wget -q --timeout=15 --tries=3 -O "$2" "$1"; }
else
	die "curl or wget is required"
fi

# latest release (without "v"), read from the redirect of
# github.com/<repo>/releases/latest: unlike api.github.com it has no
# 60-requests-per-hour limit. Falls back to the API.
latest_version() {
	url="https://github.com/$REPO/releases/latest"
	if command -v curl >/dev/null 2>&1; then
		tag=$(curl -fsSLI --connect-timeout 15 --max-time 60 -o /dev/null -w '%{url_effective}' "$url" 2>/dev/null || true)
	else
		tag=$(wget -S --spider --timeout=15 "$url" 2>&1 | sed -n 's/^ *[Ll]ocation: *\([^ ]*\).*/\1/p' | tr -d '\r' | tail -n 1)
	fi
	case "$tag" in
	*/tag/*) tag=${tag##*/tag/} ;;
	*)
		tag=$(fetch "https://api.github.com/repos/$REPO/releases/latest" 2>/dev/null |
			sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)
		;;
	esac
	echo "${tag#v}"
}

# run a command with sudo only when the target directory is not writable
as_owner() {
	if [ -w "$DIR" ]; then
		"$@"
	elif [ "$(id -u)" -eq 0 ]; then
		"$@"
	elif command -v sudo >/dev/null 2>&1; then
		sudo "$@"
	elif command -v doas >/dev/null 2>&1; then
		doas "$@"
	else
		die "$DIR is not writable and neither sudo nor doas is available (try --dir ~/.local/bin)"
	fi
}

sha256() {
	if command -v sha256sum >/dev/null 2>&1; then
		sha256sum "$1" | cut -d' ' -f1
	elif command -v shasum >/dev/null 2>&1; then
		shasum -a 256 "$1" | cut -d' ' -f1
	else
		echo ""
	fi
}

# --- target directory -------------------------------------------------------

if [ -z "$DIR" ]; then
	existing=$(command -v "$PROG" 2>/dev/null || true)
	case "$existing" in
	/*) DIR=$(dirname "$existing") ;;
	*) DIR=/usr/local/bin ;;
	esac
fi
case "$DIR" in
"~"/*) DIR="$HOME/${DIR#"~/"}" ;;
esac
TARGET="$DIR/$PROG"

if [ "$UNINSTALL" -eq 1 ]; then
	[ -e "$TARGET" ] || die "$PROG not found in $DIR"
	as_owner rm -f "$TARGET"
	echo "removed $TARGET"
	exit 0
fi

# --- platform ---------------------------------------------------------------

case "$(uname -s)" in
Linux) OS=linux ;;
Darwin) OS=darwin ;;
*) die "unsupported OS: $(uname -s) (Windows: use install.ps1 in PowerShell, see the README)" ;;
esac

if [ -z "$ARCH" ]; then
	case "$(uname -m)" in
	x86_64 | amd64) ARCH=amd64 ;;
	aarch64 | arm64) ARCH=arm64 ;;
	# armv6 build: runs on armv6 (Raspberry Pi Zero/1) and armv7/armv8l too
	armv6* | armv7* | armv8l | armhf | arm) ARCH=arm ;;
	*) die "unsupported architecture: $(uname -m) (override with --arch)" ;;
	esac
fi
case "$ARCH" in
amd64 | arm64 | arm) ;;
*) die "unsupported --arch: $ARCH (amd64, arm64 or arm)" ;;
esac
if [ "$OS" = darwin ] && [ "$ARCH" = arm ]; then
	die "no darwin/arm build"
fi

# --- version ----------------------------------------------------------------

if [ -z "$VERSION" ]; then
	echo "looking up the latest release of $REPO..."
	VERSION=$(latest_version)
	[ -n "$VERSION" ] || die "could not determine the latest release of $REPO (is github.com reachable? or pass --version)"
fi
VERSION=${VERSION#v}

FILE="$PROG-$VERSION-$OS-$ARCH"
BASE="https://github.com/$REPO/releases/download/v$VERSION"

if [ -x "$TARGET" ]; then
	current=$("$TARGET" -v 2>/dev/null | sed -n "s/^$PROG version \\([^,]*\\).*/\\1/p" || true)
	if [ "$current" = "$VERSION" ]; then
		echo "$PROG $VERSION is already installed in $TARGET"
		exit 0
	fi
	echo "updating $TARGET: ${current:-unknown} -> $VERSION"
else
	echo "installing $PROG $VERSION ($OS/$ARCH) into $TARGET"
fi

# --- download, verify, install ---------------------------------------------

TMP=$(mktemp -d 2>/dev/null || mktemp -d -t ctop-rs)
trap 'rm -rf "$TMP"' EXIT INT TERM

echo "downloading $BASE/$FILE"
download "$BASE/$FILE" "$TMP/$PROG" || die "download failed: $BASE/$FILE"

if [ "$VERIFY" -eq 1 ]; then
	# plain sh, no awk: minimal systems (e.g. a Podman-only host image) lack it
	expected=$(fetch "$BASE/sha256sums.txt" 2>/dev/null | while read -r sum name _; do
		if [ "$name" = "$FILE" ] || [ "$name" = "*$FILE" ]; then
			echo "$sum"
			break
		fi
	done || true)
	actual=$(sha256 "$TMP/$PROG")
	if [ -z "$expected" ]; then
		die "$FILE is not listed in $BASE/sha256sums.txt, so it cannot be verified (--no-verify installs it anyway)"
	elif [ -z "$actual" ]; then
		die "sha256sum or shasum is needed to verify the download (--no-verify installs it anyway)"
	elif [ "$expected" != "$actual" ]; then
		die "checksum mismatch for $FILE (expected $expected, got $actual)"
	fi
fi

chmod 755 "$TMP/$PROG"
[ -d "$DIR" ] || mkdir -p "$DIR" 2>/dev/null || as_owner mkdir -p "$DIR"
# copy next to the target, then rename: replacing a running binary in place
# fails with "text file busy"
as_owner cp "$TMP/$PROG" "$DIR/.$PROG.new"
as_owner chmod 755 "$DIR/.$PROG.new"
as_owner mv -f "$DIR/.$PROG.new" "$TARGET"

echo "$("$TARGET" -v)"
case ":$PATH:" in
*":$DIR:"*) ;;
*) echo "note: $DIR is not in PATH" ;;
esac

# Podman without Docker: ctop-rs needs the API socket of podman.socket. No note
# on an update (ctop-rs update sets CTOP_UPDATE=1: ctop-rs already works there),
# nor when any Podman socket ctop-rs could use exists. Under sudo the user who
# ran sudo is the one who runs ctop-rs, usually rootless.
podman_socket_note() {
	[ "$OS" = linux ] || return 0
	[ -z "${CTOP_UPDATE:-}" ] || return 0
	command -v podman >/dev/null 2>&1 || return 0
	[ ! -S /var/run/docker.sock ] || return 0

	uid=$(id -u)
	if [ "$uid" -eq 0 ] && [ -n "${SUDO_UID:-}" ] && [ "$SUDO_UID" != 0 ]; then
		user_uid=$SUDO_UID
	elif [ "$uid" -ne 0 ]; then
		user_uid=$uid
	else
		user_uid=""
	fi

	for sock in /run/podman/podman.sock ${XDG_RUNTIME_DIR:+"$XDG_RUNTIME_DIR/podman/podman.sock"} ${user_uid:+"/run/user/$user_uid/podman/podman.sock"}; do
		[ -S "$sock" ] && return 0
	done
	if [ -z "$user_uid" ]; then
		# root without sudo: a rootless socket of any user counts too
		for sock in /run/user/*/podman/podman.sock; do
			[ -S "$sock" ] && return 0
		done
	fi

	if [ -n "$user_uid" ]; then
		echo "note: Podman found but its API socket /run/user/$user_uid/podman/podman.sock is missing; enable it with:"
		if [ "$uid" -eq 0 ]; then
			echo "  systemctl --user enable --now podman.socket   (as ${SUDO_USER:-the user who runs $PROG}, without sudo)"
		else
			echo "  systemctl --user enable --now podman.socket"
		fi
	else
		echo "note: Podman found but its API socket /run/podman/podman.sock is missing; enable it with:"
		echo "  systemctl enable --now podman.socket   (or, for rootless Podman: systemctl --user enable --now podman.socket)"
	fi
}
podman_socket_note
