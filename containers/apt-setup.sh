#!/bin/sh
# Sets up apt in a container before anything is installed (T-133): a short timeout and retries,
# so that a stalled download is tried again soon, as the CI runner's own apt does, and, when
# UBUNTU_MIRROR is set, that mirror in place of Ubuntu's own, which on a slow day took CI past
# its 30 minutes. CI sets it to the runner's mirror. Used in the image Babawus is built in
# (apt.Containerfile) and in the clean images the .deb is installed in (package.sh).
#
# It also installs apt-retry, which runs apt-get with a hard time limit and tries again (T-208):
# apt's own timeout only catches a download that stops, not one that trickles, and a trickling
# mirror took CI past its 30 minutes three times in a week. When a try fails with UBUNTU_MIRROR
# set, the next ones use Ubuntu's own servers, since all three were once lost to the same slow
# mirror (T-231).
set -eu

cat > /usr/local/bin/apt-retry <<'RETRY'
#!/bin/sh
# apt-get with its arguments, at most 5 minutes a try, and up to 3 tries.
own_sources=/usr/local/share/ubuntu-own-sources
new_lists=false
for try in 1 2 3; do
    # Each server has package lists of its own. Packages already downloaded are used again.
    if $new_lists && timeout 120 apt-get update -qq; then
        new_lists=false
    fi
    timeout 300 apt-get "$@" && exit 0
    echo "apt-get $*: try $try failed or took too long. Downloaded so far:" >&2
    du -sh /var/lib/apt/lists /var/cache/apt/archives >&2 || true
    # A try cut short while installing leaves dpkg to finish.
    dpkg --configure -a > /dev/null 2>&1 || true
    if [ -d "$own_sources" ]; then
        echo "Using Ubuntu's own servers from now on" >&2
        cp -r "$own_sources/." /etc/apt/
        rm -r "$own_sources"
        new_lists=true
    fi
done
exit 1
RETRY
chmod 755 /usr/local/bin/apt-retry

# Ubuntu's container images delete every downloaded package when the package lists are updated,
# which apt-retry does between two tries. The file must come after their docker-clean.
cat > /etc/apt/apt.conf.d/zz-babawus <<'EOF'
#clear APT::Update::Post-Invoke;
Acquire::http::Timeout "20";
Acquire::Retries "3";
EOF

if [ -n "${UBUNTU_MIRROR:-}" ]; then
    # Ubuntu's own are kept for apt-retry.
    own_sources=/usr/local/share/ubuntu-own-sources
    mkdir -p "$own_sources/sources.list.d"
    cd /etc/apt
    for sources in sources.list.d/ubuntu.sources sources.list; do
        if [ -f "$sources" ]; then
            cp "$sources" "$own_sources/$sources"
            sed -i -E "s#https?://(archive|security)\.ubuntu\.com/ubuntu/?#$UBUNTU_MIRROR#g" \
                "$sources"
        fi
    done
fi
