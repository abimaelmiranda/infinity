#!/usr/bin/env bash
# Monta o AppImage e o pacote de atualização para Linux, com o Velopack. Só roda em um Linux.
# Precisa da ferramenta dele, uma vez: dotnet tool install --global vpk --version 1.2.161
# O primeiro argumento é de onde o app busca versões novas; o segundo, a pasta de saída.
# Exemplo: tools/instalador.sh https://github.com/dono/nome
set -euo pipefail
cd "$(dirname "$0")/.."
saida="${2:-target/instalador}"
versao="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
if [ -n "${1:-}" ]; then export INFINITY_REPOSITORY="$1"; fi
cargo build --release --package infinity --bin infinity
# Só o que vai para a pessoa: a pasta do cargo tem muito mais.
pacote="$(mktemp -d)"
trap 'rm -rf "$pacote"' EXIT
cp "${CARGO_TARGET_DIR:-target}/release/infinity" "$pacote/"
vpk pack --runtime linux-x64 --packId Infinity --packTitle Infinity --packVersion "$versao" --packDir "$pacote" \
  --mainExe infinity --icon docs/images/icon.png --categories Game --outputDir "$saida"
ls -lh "$saida"
