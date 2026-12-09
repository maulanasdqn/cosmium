#!/usr/bin/env bash
set -euo pipefail

COSMIUM_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="$(cat "$COSMIUM_ROOT/VERSION" | tr -d '[:space:]')"
TARBALL_URL="https://storage.googleapis.com/chromium-browser-official/chromium-${VERSION}.tar.xz"
TARBALL_DIR="/tmp/chromium-dl"
TARBALL_PATH="${TARBALL_DIR}/chromium-${VERSION}.tar.xz"
SRC_DIR="${COSMIUM_ROOT}/src"
PATCHES_DIR="${COSMIUM_ROOT}/patches"
ARGS_GN="${COSMIUM_ROOT}/.config/args.gn"

# shellcheck source=../.config/chromium.env
source "${COSMIUM_ROOT}/.config/chromium.env"
JOBS="${JOBS:-$(( $(nproc) - 2 ))}"

ONLY=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --only) ONLY="$2"; shift 2 ;;
    --jobs) JOBS="$2"; shift 2 ;;
    *) echo "Unknown arg: $1"; exit 1 ;;
  esac
done

should_run() {
  [[ -z "$ONLY" || "$ONLY" == "$1" ]]
}

info()  { echo -e "\033[1;34m▸ $*\033[0m"; }
ok()    { echo -e "\033[1;32m✓ $*\033[0m"; }
err()   { echo -e "\033[1;31m✗ $*\033[0m"; exit 1; }

if should_run "fetch"; then
  info "Fetching Chromium ${VERSION} source tarball..."
  if [[ -d "$SRC_DIR/chrome" ]]; then
    ok "Source already extracted at ${SRC_DIR}"
  else
    mkdir -p "$TARBALL_DIR"
    if [[ ! -f "$TARBALL_PATH" ]]; then
      info "Downloading ${TARBALL_URL} ..."
      curl -# -o "$TARBALL_PATH" "$TARBALL_URL"
    else
      ok "Tarball already downloaded"
    fi

    info "Extracting tarball (this takes a few minutes)..."
    cd "$COSMIUM_ROOT"
    tar xf "$TARBALL_PATH"
    mv "chromium-${VERSION}" src
    ok "Extracted to src/"

    info "Initializing git repo in src/ (needed for patch application)..."
    cd "$SRC_DIR"
    git init -q
    git add -A
    GIT_AUTHOR_NAME="cosmium" GIT_AUTHOR_EMAIL="cosmium@build" \
    GIT_COMMITTER_NAME="cosmium" GIT_COMMITTER_EMAIL="cosmium@build" \
    git commit -q -m "chromium ${VERSION} base"
    ok "Git repo initialized"
  fi

  if [[ ! -d "$COSMIUM_ROOT/depot_tools" ]]; then
    info "Cloning depot_tools..."
    git clone https://chromium.googlesource.com/chromium/tools/depot_tools.git \
      "$COSMIUM_ROOT/depot_tools"
  fi
  export PATH="$COSMIUM_ROOT/depot_tools:$PATH"

  cp "$COSMIUM_ROOT/.config/gclient-linux.py" "$COSMIUM_ROOT/.gclient"
  ok "Set .gclient for linux"

  info "Initializing DEPS sub-directories..."
  python3 - "$SRC_DIR" << 'PYEOF'
import os, re, sys, subprocess

src = sys.argv[1]
with open(os.path.join(src, 'DEPS')) as f:
    content = f.read()

paths = set(re.findall(r"^\s*'(src/[^']+)'\s*:", content, re.M))
paths |= set(re.findall(r'^\s*"(src/[^"]+)"\s*:', content, re.M))
scope = {'Var': lambda n: n, 'Str': str}
exec(content, scope)
paths -= {k for k, v in scope.get('deps', {}).items()
          if isinstance(v, dict) and v.get('dep_type') == 'gcs'}

count = 0
for p in sorted(paths):
    local = os.path.join(src, p.replace('src/', '', 1))
    if os.path.isdir(local) and not os.path.isdir(os.path.join(local, '.git')):
        subprocess.run(['git', 'init', '-q'], cwd=local,
                       capture_output=True)
        subprocess.run(['git', 'add', '-A'], cwd=local,
                       capture_output=True)
        env = {**os.environ,
               'GIT_AUTHOR_NAME': 'cosmium',
               'GIT_AUTHOR_EMAIL': 'c@b',
               'GIT_COMMITTER_NAME': 'cosmium',
               'GIT_COMMITTER_EMAIL': 'c@b'}
        subprocess.run(['git', 'commit', '-q', '--allow-empty', '-m', 'base'],
                       cwd=local, capture_output=True, env=env)
        count += 1
print(f"  initialized {count} sub-directories")
PYEOF
  ok "DEPS directories ready"

  info "Running gclient hooks..."
  cd "$COSMIUM_ROOT"
  gclient runhooks 2>&1 | tail -5
  ok "Hooks complete"

  if [[ "$(cat "$SRC_DIR/build/util/LASTCHANGE.committime" 2>/dev/null || echo 0)" == "0" ]]; then
    python3 - "$SRC_DIR" "$VERSION" << 'PYEOF'
import os, sys, time

src, version = sys.argv[1], sys.argv[2]
stamp = int(os.path.getmtime(os.path.join(src, 'chrome', 'VERSION')))
util = os.path.join(src, 'build', 'util')
with open(os.path.join(util, 'LASTCHANGE.committime'), 'w') as f:
    f.write(str(stamp))
with open(os.path.join(util, 'LASTCHANGE'), 'w') as f:
    f.write(f"LASTCHANGE={'0' * 40}-refs/tags/{version}\n"
            f"LASTCHANGE_YEAR={time.gmtime(stamp).tm_year}\n")
PYEOF
    ok "Set LASTCHANGE to the tarball date"
  fi

  if ! python3 "$SRC_DIR/tools/clang/scripts/update.py" --print-revision \
       >/dev/null 2>&1; then
    info "Downloading Clang toolchain..."
    python3 "$SRC_DIR/tools/clang/scripts/update.py"
  fi
  CLANG_REV="$(python3 "$SRC_DIR/tools/clang/scripts/update.py" --print-revision 2>/dev/null)" \
    || err "Clang toolchain still missing/invalid after update.py"
  ok "Clang toolchain ready (${CLANG_REV})"
fi

if should_run "patch"; then
  info "Applying cosmium patches..."
  cd "$SRC_DIR"
  while IFS= read -r patch; do
    patch="$(echo "$patch" | tr -d '[:space:]')"
    [[ -z "$patch" || "$patch" == \#* ]] && continue
    if git apply --check "$PATCHES_DIR/$patch" 2>/dev/null; then
      git apply --whitespace=nowarn "$PATCHES_DIR/$patch"
      ok "  $patch"
    else
      echo "  ⏭  $patch (already applied or N/A)"
    fi
  done < "$PATCHES_DIR/series"
  ok "Patches done"
fi

if should_run "build"; then
  export PATH="$COSMIUM_ROOT/depot_tools:$PATH"

  unset PKG_CONFIG_PATH PKG_CONFIG_LIBDIR

  LDCONFIG="$(command -v ldconfig || echo /sbin/ldconfig)"
  if LIB_NAMES="$("$LDCONFIG" -p 2>/dev/null | awk 'NR > 1 { print $1 }')"; then
    MISSING_PKGS=()
    while read -r lib pkg; do
      grep -qxF "$lib" <<< "$LIB_NAMES" || MISSING_PKGS+=("$pkg")
    done << 'EOF'
libglib-2.0.so.0 libglib2.0-0
libnss3.so libnss3
libnspr4.so libnspr4
libatk-1.0.so.0 libatk1.0-0
libatk-bridge-2.0.so.0 libatk-bridge2.0-0
libcups.so.2 libcups2
libdrm.so.2 libdrm2
libdbus-1.so.3 libdbus-1-3
libxkbcommon.so.0 libxkbcommon0
libXcomposite.so.1 libxcomposite1
libXdamage.so.1 libxdamage1
libXfixes.so.3 libxfixes3
libXrandr.so.2 libxrandr2
libgbm.so.1 libgbm1
libpango-1.0.so.0 libpango-1.0-0
libcairo.so.2 libcairo2
libasound.so.2 libasound2
libX11.so.6 libx11-6
libX11-xcb.so.1 libx11-xcb1
libxcb.so.1 libxcb1
libXext.so.6 libxext6
libexpat.so.1 libexpat1
libxshmfence.so.1 libxshmfence1
libgtk-3.so.0 libgtk-3-0
libudev.so.1 libudev1
EOF
    [[ ${#MISSING_PKGS[@]} -eq 0 ]] || err "Host build tools cannot load missing runtime libraries. Install them: apt-get install ${MISSING_PKGS[*]}"
    ok "Runtime libraries for host build tools found"
  fi

  cd "$SRC_DIR"

  info "Running gn gen..."
  mkdir -p "$BUILD_OUT"
  ARGS=$(grep -v '^#' "$ARGS_GN" | grep -v '^$' | tr '\n' ' ')
  gn gen "$BUILD_OUT" --args="$ARGS"
  ok "Generated $(wc -l < "$BUILD_OUT/build.ninja" | tr -d ' ') ninja rules"

  info "Building chrome with -j${JOBS}..."
  ninja -C "$BUILD_OUT" chrome -j"$JOBS"
  ok "Build complete!"

  if [[ -f "$BUILD_OUT/chrome" ]]; then
    SIZE=$(du -sh "$BUILD_OUT/chrome" | cut -f1)
    ok "Binary: ${BUILD_OUT}/chrome (${SIZE})"
  fi
fi

echo ""
info "🎉 Cosmium ${VERSION} Linux x86_64 build finished!"
