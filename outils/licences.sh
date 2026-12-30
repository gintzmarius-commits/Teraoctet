#!/bin/sh
# Reunit les licences des briques libres que contiennent nos programmes : licences.sh NOM DOSSIER...
# Chaque dossier a un Cargo.toml deja fabrique. Ecrit /usr/share/doc/teraoctet/licences-NOM.txt.gz dans l'ISO.
set -e
ici=$(cd "$(dirname "$0")" && pwd)
nom=$1; shift
sortie=$ici/../config/includes.chroot/usr/share/doc/teraoctet
briques=${CARGO_HOME:-$HOME/.cargo}/registry/src
textes=$(mktemp -d)
liste=$(mktemp)
for d; do
  cargo tree --locked --manifest-path "$d/Cargo.toml" -e normal --prefix none --format '{p}|{l}' >> "$liste"
done
mkdir -p "$sortie"
{
  cat "$ici/licences.txt"
  sed 's/ (\*)$//' "$liste" | sort -u | while IFS='|' read -r brique licence; do
    b=${brique%% *}; v=${brique#* v}; v=${v%% *}; ref=
    for f in "$briques"/*/"$b-$v"/[Ll][Ii][Cc][Ee][Nn]* "$briques"/*/"$b-$v"/COPY* "$briques"/*/"$b-$v"/NOTICE*; do
      if [ -f "$f" ]; then
        n=$(md5sum < "$f" | cut -c1-8); cp "$f" "$textes/$n"; ref="$ref $n"
      fi
    done
    echo "$b $v : ${licence:-Teraoctet}${ref:+ (textes$ref)}"
  done
  for f in "$textes"/*; do
    printf '\n======== texte %s ========\n\n' "${f##*/}"; cat "$f"
  done
} | gzip -9n > "$sortie/licences-$nom.txt.gz"
rm -r "$textes" "$liste"
[ "$(zcat "$sortie/licences-$nom.txt.gz" | grep -c '^======== texte')" -gt 3 ]
ls -l "$sortie/licences-$nom.txt.gz"
