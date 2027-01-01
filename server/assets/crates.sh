# Gives cargo a folder it can write in, made of links to the crates of the user, then runs what follows.
# The crates of the user stay read-only: what is fetched here goes with the sandbox. One that cannot be linked is
# fetched again: that is no reason to fail, nor to say anything among the words of the program.
{
  mine="$HOME/.cargo/registry"
  for from in "$CRATES"/cache/*/ "$CRATES"/src/*/; do
    [ -d "$from" ] || continue
    to="$mine${from#"$CRATES"}"
    mkdir -p "$to" && find "$from" -mindepth 1 -maxdepth 1 -exec ln -s -t "$to" {} +
  done
  [ -d "$CRATES/index" ] && mkdir -p "$mine" && cp -rs "$CRATES/index" "$mine/"
} >/dev/null 2>&1
unset CRATES mine from to
exec "$@"
