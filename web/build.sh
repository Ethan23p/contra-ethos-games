#!/usr/bin/env bash
# Builds every web app into target/site/, the folder GitHub Pages serves at
# play.contra-ethos.com. The game select screen (apps/home) is the site's root; every
# other app lands in its own subfolder: /sandbox/, /dice/, /blob/, /palette/.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
out="$root/target/site"
apps=(sandbox dice blob palette)

# Empty the folder rather than deleting it, so a local server running inside it survives.
mkdir -p "$out"
find "$out" -mindepth 1 -delete
for app in "${apps[@]}"; do
  # Trunk has to run from the app's own folder. MSYS_NO_PATHCONV stops Git Bash on
  # Windows from rewriting "/sandbox/" into "C:/Program Files/Git/sandbox/"; the
  # --dist path is relative, so it needs no conversion either.
  (cd "$root/apps/$app" && MSYS_NO_PATHCONV=1 trunk build --release --public-url "/$app/" --dist "../../target/site/$app")
done
# Size budget per game, gzipped as the wasm travels. Over it, the build fails and nothing deploys.
budget=1250000
for app in dice blob; do
  size=$(gzip -9c "$out/$app"/*_bg.wasm | wc -c)
  echo "$app: $size bytes gzipped (budget $budget)"
  if [ "$size" -gt "$budget" ]; then
    echo "$app is over its size budget" >&2
    exit 1
  fi
done
# Trunk empties its --dist folder, so the root app builds beside the site and is copied in.
(cd "$root/apps/home" && MSYS_NO_PATHCONV=1 trunk build --release --public-url "/" --dist "../../target/site-home")
cp -r "$root/target/site-home/." "$out/"
cp "$root/web/CNAME" "$out/"
echo "site built in $out"
