#!/bin/sh
# Downloads the pose models (and a test photo) that lumencast-pose uses into models/, checks
# each file against a pinned SHA-256 and writes models/LICENSES.md with where every file came
# from and its licence. The models are not in git (tens of MB each); run this once per checkout.
#
#   scripts/fetch-models.sh            everything below
#   scripts/fetch-models.sh rtmo-s     only the named items (rtmo-s, rtmo-t, movenet, test-image)
#   scripts/fetch-models.sh --out DIR  put the files in DIR instead of models/
#
# Files that are already there with the right hash are not downloaded again.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
out="$root/models"
wanted=""
while [ $# -gt 0 ]; do
    case "$1" in
        --out)
            [ $# -ge 2 ] || { echo "error: --out needs a folder" >&2; exit 1; }
            out=$2
            shift
            ;;
        -h | --help)
            sed -n '2,10p' "$0" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        rtmo-s | rtmo-t | movenet | test-image) wanted="$wanted $1" ;;
        *) echo "error: unknown item '$1' (try --help)" >&2; exit 1 ;;
    esac
    shift
done
[ -n "$wanted" ] || wanted="rtmo-s rtmo-t movenet test-image"

for tool in curl unzip; do
    command -v "$tool" >/dev/null 2>&1 || { echo "error: '$tool' was not found" >&2; exit 1; }
done
if command -v shasum >/dev/null 2>&1; then
    sha256() { shasum -a 256 "$1" | cut -d ' ' -f 1; }
elif command -v sha256sum >/dev/null 2>&1; then
    sha256() { sha256sum "$1" | cut -d ' ' -f 1; }
else
    echo "error: neither shasum nor sha256sum was found" >&2
    exit 1
fi

mkdir -p "$out/test"
out=$(cd "$out" && pwd)
tmp=$(mktemp -d "${TMPDIR:-/tmp}/lumencast-models.XXXXXX")
trap 'rm -rf "$tmp"' EXIT

# has FILE SHA: the file exists and matches.
has() { [ -f "$1" ] && [ "$(sha256 "$1")" = "$2" ]; }

# check FILE SHA: fails loudly on a mismatch (a changed upstream file must be reviewed, not used).
check() {
    got=$(sha256 "$1")
    if [ "$got" != "$2" ]; then
        echo "error: $(basename "$1") has SHA-256 $got, expected $2" >&2
        echo "       the upstream file changed; check it and update the pin in $0" >&2
        exit 1
    fi
}

if [ -t 2 ]; then progress=--progress-bar; else progress=-sS; fi
download() { curl -fL --retry 3 $progress -A "lumencast-fetch-models/1" -o "$2" "$1"; }

# fetch_file URL SHA DEST
fetch_file() {
    if has "$3" "$2"; then
        echo "ok      $(basename "$3")"
        return
    fi
    echo "fetch   $(basename "$3")"
    download "$1" "$tmp/file"
    check "$tmp/file" "$2"
    mv "$tmp/file" "$3"
}

# fetch_zipped URL ZIP_SHA MEMBER FILE_SHA DEST: one file out of a zip archive.
fetch_zipped() {
    if has "$5" "$4"; then
        echo "ok      $(basename "$5")"
        return
    fi
    echo "fetch   $(basename "$5") (from $(basename "$1"))"
    download "$1" "$tmp/archive.zip"
    check "$tmp/archive.zip" "$2"
    unzip -o -q "$tmp/archive.zip" "$3" -d "$tmp/unzipped"
    check "$tmp/unzipped/$3" "$4"
    mv "$tmp/unzipped/$3" "$5"
    rm -rf "$tmp/unzipped" "$tmp/archive.zip"
}

RTMO_S_URL=https://download.openmmlab.com/mmpose/v1/projects/rtmo/onnx_sdk/rtmo-s_8xb32-600e_body7-640x640-dac2bf74_20231211.zip
RTMO_S_ZIP=3da7ad88b209f9da8be87ba5c325610639af04de3b5c8a96649b98cd9e2848a2
RTMO_S_MEMBER=end2end.onnx
RTMO_S_SHA=d0703d40d19f3921da51ae725402d5fdae4d2478c7442072d3101bd396f370d8

RTMO_T_URL=https://download.openmmlab.com/mmpose/v1/projects/rtmo/onnx_sdk/rtmo-t_8xb32-600e_body7-416x416-f48f75cb_20231219.zip
RTMO_T_ZIP=6c71dea1d9d948917f2c562d58c881e4a11d7c8ce335d2920bcaa73d75e7c898
RTMO_T_MEMBER=end2end.onnx
RTMO_T_SHA=20aad6e2e42359cac1c5b4a0b2da00e29bfe91a72a782fdcf287d273a04c1b24

# Pinned to a commit of the Hugging Face repo, so the bytes cannot change under the hash.
MOVENET_URL=https://huggingface.co/Xenova/movenet-multipose-lightning/resolve/8506174df310cf154b97352afa98d1ea4b1e4b47/onnx/model.onnx
MOVENET_SHA=60f724a56f0119d22d2afcf530019db307c77d4ea598eb5bd53bb65afe93930d

TEST_URL=https://upload.wikimedia.org/wikipedia/commons/1/1e/Young_people_walking_in_the_street%2C_Hungary_2011.jpg
TEST_SHA=33d3c85ed340ac0756012c4ca0b0356078fe835cd8843e21e7c2dc06d9e77708

for item in $wanted; do
    case "$item" in
        rtmo-s) fetch_zipped "$RTMO_S_URL" "$RTMO_S_ZIP" "$RTMO_S_MEMBER" "$RTMO_S_SHA" "$out/rtmo-s-640.onnx" ;;
        rtmo-t) fetch_zipped "$RTMO_T_URL" "$RTMO_T_ZIP" "$RTMO_T_MEMBER" "$RTMO_T_SHA" "$out/rtmo-t-416.onnx" ;;
        movenet) fetch_file "$MOVENET_URL" "$MOVENET_SHA" "$out/movenet-multipose-lightning.onnx" ;;
        test-image) fetch_file "$TEST_URL" "$TEST_SHA" "$out/test/people-walking.jpg" ;;
    esac
done

cat >"$out/LICENSES.md" <<EOF
# Third-party files in this folder

Downloaded by \`scripts/fetch-models.sh\`; not part of the Lumencast source and not in git.
Each file is checked against the SHA-256 below.

| File | Licence | Source | SHA-256 |
|---|---|---|---|
| \`rtmo-s-640.onnx\` | Apache-2.0 (OpenMMLab MMPose, RTMO-s body7, 640x640) | $RTMO_S_URL (\`$RTMO_S_MEMBER\`) | \`$RTMO_S_SHA\` |
| \`rtmo-t-416.onnx\` | Apache-2.0 (OpenMMLab MMPose, RTMO-t body7, 416x416) | $RTMO_T_URL (\`$RTMO_T_MEMBER\`) | \`$RTMO_T_SHA\` |
| \`movenet-multipose-lightning.onnx\` | Apache-2.0 (Google MoveNet MultiPose Lightning, ONNX by Xenova) | $MOVENET_URL | \`$MOVENET_SHA\` |
| \`test/people-walking.jpg\` | CC0 1.0 (Keymeulen, "Young people walking in the street, Hungary 2011", https://commons.wikimedia.org/wiki/File:Young_people_walking_in_the_street,_Hungary_2011.jpg) | $TEST_URL | \`$TEST_SHA\` |

- RTMO: https://github.com/open-mmlab/mmpose/tree/main/projects/rtmo (code and released weights
  Apache-2.0). The body7 weights were trained on seven public pose datasets (COCO, AI Challenger,
  CrowdPose, MPII, sub-JHMDB, Halpe, PoseTrack18), each with its own terms.
- MoveNet: https://huggingface.co/Xenova/movenet-multipose-lightning (card: Apache-2.0), a
  conversion of Google's MoveNet MultiPose Lightning (Apache-2.0).
EOF
echo "wrote   $out/LICENSES.md"
