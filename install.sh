#!/bin/sh
# MantoFlashPdf installer (Linux): copies the executables and the
# guaranteed font bundle into a folder on your PATH. No root, no
# registry, no daemon - delete the folder and it is gone.
#
# From inside the extracted archive:
#   ./install.sh              copies to ~/.local/bin
#   ./install.sh --dest DIR   copies to DIR instead
set -eu

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
dest=$HOME/.local/bin

while [ $# -gt 0 ]; do
    case "$1" in
        --dest)
            [ $# -ge 2 ] || { echo "install.sh: --dest wants a directory" >&2; exit 2; }
            dest=$2
            shift 2
            ;;
        -h|--help)
            echo "usage: ./install.sh [--dest DIR]"
            exit 0
            ;;
        *)
            echo "install.sh: unknown argument: $1" >&2
            echo "usage: ./install.sh [--dest DIR]" >&2
            exit 2
            ;;
    esac
done

# The truth about glibc: the release binaries are built on
# Ubuntu 22.04 (glibc 2.35). An older system may refuse to start
# them - the warning says it before the loader does.
glibc=$(ldd --version 2>/dev/null | sed -n '1s/.* \([0-9][0-9]*\.[0-9][0-9]*\).*/\1/p')
if [ -n "$glibc" ] && [ "$(awk -v a="$glibc" -v b=2.35 'BEGIN { print (a < b) }')" = "1" ]; then
    echo "WARNING: this system speaks glibc $glibc, the binaries want 2.35 or newer."
    echo "         A newer distro (Debian 12+, Ubuntu 22.04+) is the safe ground."
fi

for bin in MantoFlashPdf-CLI MantoFlashPdf-GUI; do
    [ -f "$here/$bin" ] || { echo "install.sh: $bin not found next to me" >&2; exit 1; }
done

mkdir -p "$dest"
cp "$here/MantoFlashPdf-CLI" "$here/MantoFlashPdf-GUI" "$dest/"
chmod +x "$dest/MantoFlashPdf-CLI" "$dest/MantoFlashPdf-GUI"

# The guaranteed OFL font bundle (ADR-0021): the binaries look for
# a fonts directory next to themselves.
if [ -d "$here/fonts" ]; then
    rm -rf "$dest/fonts"
    cp -r "$here/fonts" "$dest/fonts"
fi

case ":$PATH:" in
    *":$dest:"*) ;;
    *)
        echo "NOTE: $dest is not on your PATH - add it to ~/.profile:"
        echo "      export PATH=\"$dest:\$PATH\""
        ;;
esac

echo "Installed:"
echo "  $dest/MantoFlashPdf-CLI   the command line"
echo "  $dest/MantoFlashPdf-GUI   the GUI"
if [ -d "$dest/fonts" ]; then
    echo "  $dest/fonts               the guaranteed font bundle"
fi

echo
echo "The CLI needs nothing but this system. The GUI wants a desktop"
echo "session (X11 or Wayland); the file dialogs speak xdg-desktop-portal,"
echo "which every mainstream desktop carries."
