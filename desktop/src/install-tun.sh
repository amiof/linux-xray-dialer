#!/bin/sh
# Invoked by pkexec. The verified binary arrives on stdin, never via a root-opened user path.
set -eu
PATH=/usr/sbin:/usr/bin:/sbin:/bin
export PATH
umask 077
case ${PKEXEC_UID:-} in ''|*[!0-9]*) exit 1;; esac
base=/usr/local/libexec/native-dialer
for dir in /usr/local /usr/local/libexec "$base"; do
    if [ ! -e "$dir" ]; then mkdir -m 755 "$dir"; fi
    [ ! -L "$dir" ] && [ -d "$dir" ] && [ "$(stat -c %u "$dir")" = 0 ] || exit 1
    [ -z "$(find "$dir" -maxdepth 0 -perm /022 -print)" ] || exit 1
done
case "$2" in sing-box|xray) dest="$base/$2-$PKEXEC_UID";; *) exit 1;; esac
tmp=$(mktemp "$base/.install.XXXXXXXX")
trap 'rm -f -- "$tmp"' EXIT
cat > "$tmp"
actual=$(sha256sum "$tmp")
[ "${actual%% *}" = "$1" ] || exit 1
chmod 700 "$tmp"
setfacl -m "u:$PKEXEC_UID:r-x" "$tmp"
setcap cap_net_admin=ep "$tmp"
mv -fT "$tmp" "$dest"
printf '%s\n' "$dest"
