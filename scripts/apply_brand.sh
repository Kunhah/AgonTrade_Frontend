#!/bin/sh
# Rebrands a source tree in place, so one codebase can ship as more than one site.
#
#   apply_brand.sh <brand> <dir>...
#
# `agontrade` is the source of truth and a no-op. Any other brand rewrites the
# display name in every text file under the given dirs and, for a dir named
# `images`, overlays the logos from brands/<brand>/images/.
#
# Only the whole word `AgonTrade` is replaced. Identifiers that merely contain
# it (AgonTradeLogoV3, AgonTrade_Bot, AgonTradeWebSocketClient) and the
# lowercase form used in crate names, domains, cookies and storage keys are left
# alone, so the rewritten tree still compiles and still talks to the same backend.
# Keep it that way when adding copy: write the brand as `AgonTrade` and it
# follows the build; spell it any other way and it will not.
set -eu

[ "$#" -ge 1 ] || { echo "usage: $0 <brand> <dir>..." >&2; exit 2; }
brand="$1"
shift

#
# Logo paths are rewritten too, because a brand's logos need not share the source's
# file names or format: Agon ships PNG/ICO, so every reference to an AgonTrade
# SVG is pointed at a `brand-*` file overlaid from brands/agon/images/. Keep the
# `brand-` prefix on overlay rasters: the Dockerfile's raster prune spares it.
# "Agon Trade" already says trade, so "AgonTrade Trading" collapses to it
# rather than reading "Agon Trade Trading".
case "$brand" in
  agontrade) exit 0 ;;
  agon)
    name="Agon Trade"
    logos='
      s{image/svg\+xml(\\?" href=\\?")/images/favicon\.svg}{image/x-icon$1/images/brand-favicon.ico}g;
      s{/images/favicon\.svg}{/images/brand-favicon.ico}g;
      s{/images/AgonTradeLogoV3\(nobg\)\.svg}{/images/brand-icon.png}g;
      s{/images/AgonTradeLogoV3\(logo\)\.svg}{/images/brand-touch-icon.png}g;
      s{/images/AgonTradeLogoV2\((?:nobg|logonobg)\)\.svg}{/images/brand-icon-512.png}g;
      s{/images/AgonTradeLogoV2(?:\(logo\))?\.svg}{/images/brand-touch-icon.png}g;
      s/\bAgonTrade Trading\b/Agon Trade/g;
    '
    ;;
  *) echo "apply_brand: unknown brand '$brand'" >&2; exit 2 ;;
esac

brand_dir="$(cd "$(dirname "$0")/.." && pwd)/brands/$brand"

for dir in "$@"; do
  [ -d "$dir" ] || { echo "apply_brand: no such dir '$dir'" >&2; exit 2; }
  find "$dir" -type f \( \
      -name '*.rs' -o -name '*.json' -o -name '*.html' -o -name '*.css' -o \
      -name '*.js' -o -name '*.md' -o -name '*.txt' -o -name '*.xml' \
    \) -print0 \
    | xargs -0 -r perl -pi -e "$logos s/\\bAgonTrade\\b/$name/g"

  if [ "$(basename "$dir")" = images ] && [ -d "$brand_dir/images" ]; then
    cp "$brand_dir"/images/* "$dir"/
  fi
done

echo "apply_brand: $brand applied to $*"
