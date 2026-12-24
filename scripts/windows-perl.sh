#!/bin/sh
# Perl completo para compilar OpenSSL en los ejecutores Windows de GitHub. El
# perl de Git no trae los módulos que usa OpenSSL; se indica Strawberry Perl.
#
# La ruta es siempre la misma. Si el ejecutor ya trae Strawberry Perl se usa
# el suyo, que forma parte de su imagen como el compilador; si no, se instala
# con Chocolatey la versión fijada en `scripts/tools.properties`, nunca «la
# última». En los dos casos queda en el registro del trabajo qué Perl se usa,
# de dónde sale y su versión, y un aviso si no es la fijada.
#
# Lo llama `.github/actions/rust`; escribe OPENSSL_SRC_PERL en GITHUB_ENV.
set -eu
[ $# -eq 0 ] || {
  printf '%s\n' "Uso: sh scripts/windows-perl.sh" >&2
  exit 2
}
cd "$(dirname "$0")/.."
perl=C:/Strawberry/perl/bin/perl.exe
pinned=$(sh scripts/version.sh strawberryperl)
if [ -x "$perl" ]; then
  origin="imagen del ejecutor"
else
  choco install strawberryperl --version "$pinned" --no-progress -y
  origin="Chocolatey, strawberryperl $pinned"
fi
"$perl" -MLocale::Maketext::Simple -e1
found=$("$perl" -e 'printf "%vd", $^V')
printf '%s\n' "Perl para OpenSSL: $perl, versión $found ($origin)"
# La versión del paquete es la de Perl más un cuarto número de empaquetado.
case "$pinned" in
  "$found".*) ;;
  *) printf '%s\n' "::notice::El Perl del ejecutor es $found; scripts/tools.properties fija strawberryperl $pinned." ;;
esac
# Valor fijo: nada de lo que escribe este guion viene de fuera del repositorio.
printf '%s\n' "OPENSSL_SRC_PERL=$perl" >>"$GITHUB_ENV"
