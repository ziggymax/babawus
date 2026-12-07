#!/bin/sh
# Sets up apt in a container before anything is installed (T-133): a short timeout and retries,
# so that a stalled download is tried again soon, as the CI runner's own apt does, and, when
# UBUNTU_MIRROR is set, that mirror in place of Ubuntu's own, which on a slow day took CI past
# its 30 minutes. CI sets it to the runner's mirror. Used in the image Babawus is built in
# (apt.Containerfile) and in the clean images the .deb is installed in (package.sh).
#
# It also installs apt-retry, which runs apt-get with a hard time limit and tries again (T-208):
# apt's own timeout only catches a download that stops, not one that trickles, and a trickling
# mirror took CI past its 30 minutes three times in a week.
set -eu

cat > /usr/local/bin/apt-retry <<'RETRY'
#!/bin/sh
# apt-get with its arguments, at most 5 minutes a try, and up to 3 tries.
for try in 1 2 3; do
    timeout 300 apt-get "$@" && exit 0
    echo "apt-get $*: try $try failed or took too long" >&2
    # A try cut short while installing leaves dpkg to finish.
    dpkg --configure -a > /dev/null 2>&1 || true
done
exit 1
RETRY
chmod 755 /usr/local/bin/apt-retry

cat > /etc/apt/apt.conf.d/99babawus <<'EOF'
Acquire::http::Timeout "20";
Acquire::Retries "3";
EOF

if [ -n "${UBUNTU_MIRROR:-}" ]; then
    for sources in /etc/apt/sources.list.d/ubuntu.sources /etc/apt/sources.list; do
        if [ -f "$sources" ]; then
            sed -i -E "s#https?://(archive|security)\.ubuntu\.com/ubuntu/?#$UBUNTU_MIRROR#g" \
                "$sources"
        fi
    done
fi
