#!/usr/bin/env bash
# Installs a .deb with apt in a fresh container, runs it, then removes it and checks that
# nothing is left. Usage: tools/check-deb.sh <file.deb> <image>   (image: ubuntu:24.04,
# debian:13). DOCKER_CPUS limits the container's cores. With OLD_DEB set to an earlier
# package, that one is installed first and the install under test is an upgrade.
set -euo pipefail

deb=$(realpath "${1:?usage: check-deb.sh file.deb image}")
image=${2:?usage: check-deb.sh file.deb image}
cpus=()
[ -z "${DOCKER_CPUS:-}" ] || cpus=(--cpus "$DOCKER_CPUS")

old=()
[ -z "${OLD_DEB:-}" ] || old=(-v "$(realpath "$OLD_DEB")":/old.deb:ro)

docker run --rm "${cpus[@]}" "${old[@]}" -v "$deb":/pkg.deb:ro "$image" bash -euo pipefail -c '
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
if [ -e /old.deb ]; then
    apt-get install -y --no-install-recommends /old.deb
    echo "--- upgrade from $(dpkg-query -W -f="\${Version}" cosmic-ext-cairn)"
fi
apt-get install -y --no-install-recommends /pkg.deb
echo "installed: $(dpkg-query -W -f="\${Version}" cosmic-ext-cairn)"

echo "--- version"
cosmic-ext-cairn --version

echo "--- help"
cosmic-ext-cairn --help

echo "--- files"
dpkg -L cosmic-ext-cairn | sort > /tmp/files
dpkg-query -W -f="\${Conffiles}" cosmic-ext-cairn | awk "NF {print \$1}" > /tmp/conffiles
echo "conffiles: $(tr "\n" " " < /tmp/conffiles)"
for f in /usr/bin/cosmic-ext-cairn \
    /usr/share/applications/dev.kuiperbelt.Cairn.desktop \
    /usr/share/applications/io.github.prestonbrown.cosmic_ext_cairn.desktop \
    /usr/share/icons/hicolor/scalable/apps/dev.kuiperbelt.Cairn.svg \
    /usr/share/icons/hicolor/symbolic/apps/dev.kuiperbelt.Cairn-symbolic.svg \
    /usr/share/metainfo/dev.kuiperbelt.Cairn.metainfo.xml \
    /usr/share/doc/cosmic-ext-cairn/copyright; do
    test -e "$f" || { echo "missing $f"; exit 1; }
done
# Container images drop man pages and most docs from what dpkg unpacks, so these two
# are checked in the package itself.
dpkg-deb -c /pkg.deb > /tmp/contents
for f in ./usr/share/man/man1/cosmic-ext-cairn.1.gz \
    ./usr/share/doc/cosmic-ext-cairn/THIRD-PARTY-LICENSES.md.gz; do
    grep -q " $f\$" /tmp/contents || { echo "not in the package: $f"; exit 1; }
done

echo "--- dependencies"
dpkg -s cosmic-ext-cairn | grep -E "^(Depends|Recommends|Suggests):"
missing=$(ldd /usr/bin/cosmic-ext-cairn | grep "not found" || true)
test -z "$missing" || { echo "unresolved libraries:"; echo "$missing"; exit 1; }

# Leftovers are files from the package that are still on disk. After remove only
# configuration files (conffiles) may stay; after purge nothing may.
leftovers() {
    while read -r f; do
        if [ -f "$f" ] || [ -L "$f" ]; then echo "$f"; fi
    done < /tmp/files
}

echo "--- remove"
apt-get remove -y cosmic-ext-cairn
leftovers | sort > /tmp/left
hash -r
if ! command -v cosmic-ext-cairn > /dev/null; then echo "binary gone"; else echo "still on PATH"; exit 1; fi
unexpected=$(grep -vxFf /tmp/conffiles /tmp/left || true)
test -z "$unexpected" || { echo "left behind after remove: $unexpected"; exit 1; }
echo "kept after remove (conffiles): $(tr "\n" " " < /tmp/left)"

echo "--- purge"
# A package with no configuration files is gone from the dpkg database after remove, so there is
# nothing left for apt to purge.
if dpkg -s cosmic-ext-cairn > /dev/null 2>&1; then
    apt-get purge -y cosmic-ext-cairn > /dev/null
else
    echo "no configuration files: remove already purged it"
fi
left=$(leftovers)
test -z "$left" || { echo "left behind after purge: $left"; exit 1; }
test -z "$(dpkg -l | grep cosmic-ext-cairn || true)"
echo "OK $(cat /etc/os-release | sed -n "s/^PRETTY_NAME=//p")"
'
