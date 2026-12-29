#!/bin/sh
set -eu
PATH=/usr/sbin:/usr/bin:/sbin:/bin
export PATH
test -d /run/systemd/system || { echo "DNS protection requires systemd" >&2; exit 1; }
set --
command -v nft >/dev/null || set -- "$@" nftables
if ! command -v resolvectl >/dev/null; then
    if command -v apt-get >/dev/null || command -v dnf >/dev/null; then
        set -- "$@" systemd-resolved
    else
        echo "Install systemd-resolved with resolvectl first" >&2
        exit 1
    fi
fi
if [ "$#" -gt 0 ]; then
    if command -v apt-get >/dev/null; then
        DEBIAN_FRONTEND=noninteractive apt-get install -y --no-remove "$@"
    elif command -v dnf >/dev/null; then
        dnf install -y "$@"
    elif command -v pacman >/dev/null; then
        pacman -S --needed --noconfirm "$@"
    else
        echo "Install these packages first: $*" >&2
        exit 1
    fi
fi
nft_path=$(command -v nft)
systemctl is-active --quiet systemd-resolved.service || systemctl enable --now systemd-resolved.service
cd /etc/systemd/system
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
cat > "$tmp/native-dialer-dns.service" <<'UNIT'
[Unit]
Description=Protect DNS on Native Dialer TUN
BindsTo=sys-subsystem-net-devices-ndtun0.device
After=sys-subsystem-net-devices-ndtun0.device systemd-resolved.service
Requires=systemd-resolved.service

[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart=/usr/sbin/nft -f /etc/systemd/system/native-dialer-dns.nft
ExecStart=/usr/bin/resolvectl dns ndtun0 172.29.254.2
ExecStart=/usr/bin/resolvectl domain ndtun0 ~.
ExecStopPost=-/usr/bin/resolvectl revert ndtun0
ExecStopPost=-/usr/sbin/nft delete table inet native_dialer_dns

[Install]
WantedBy=sys-subsystem-net-devices-ndtun0.device
UNIT
cat > "$tmp/native-dialer-dns.nft" <<'RULES'
table inet native_dialer_dns {
  chain output {
    type filter hook output priority filter; policy accept;
    oifname { "lo", "ndtun0" } accept
    meta l4proto { tcp, udp } th dport { 53, 853 } reject
  }
}
RULES
sed -i "s|/usr/sbin/nft|$nft_path|g" "$tmp/native-dialer-dns.service"
nft --check -f "$tmp/native-dialer-dns.nft"
sed -e 's/ndtun0/ndsys0/g' -e 's/native_dialer_dns/native_dialer_system_dns/g' -e '/resolvectl/d' -e 's/native-dialer-dns.nft/native-dialer-system-dns.nft/' "$tmp/native-dialer-dns.service" > "$tmp/native-dialer-system-dns.service"
sed -e 's/ndtun0/ndsys0/g' -e 's/native_dialer_dns/native_dialer_system_dns/g' "$tmp/native-dialer-dns.nft" > "$tmp/native-dialer-system-dns.nft"
chmod 644 "$tmp"/*
mv -fT "$tmp/native-dialer-dns.nft" native-dialer-dns.nft
mv -fT "$tmp/native-dialer-dns.service" native-dialer-dns.service
mv -fT "$tmp/native-dialer-system-dns.nft" native-dialer-system-dns.nft
mv -fT "$tmp/native-dialer-system-dns.service" native-dialer-system-dns.service
systemctl daemon-reload
systemctl enable native-dialer-dns.service native-dialer-system-dns.service
