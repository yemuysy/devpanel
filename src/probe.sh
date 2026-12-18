# Fixed read-only Unix inventory. No host/user arguments are interpolated.
export LC_ALL=C
PATH="$PATH:/usr/sbin:/sbin:/usr/local/bin:/opt/homebrew/bin"
os=$(uname -s) || exit 1
printf 'os\t%s\n' "$os"
unavailable() {
  case "$2" in
    *'ermission denied'*|*'ccess denied'*|*'ot permitted'*|*'uthentication required'*) reason=denied ;;
    *'not found'*) reason=missing ;;
    *) reason=unavailable ;;
  esac
  printf 'notice\t%s\t%s\n' "$1" "$reason"
}
case "$os" in
  Linux)
    if ! command -v ss >/dev/null; then
      printf 'notice\tports\tmissing\n'
    elif listing=$(ss -H -ltnp 2>&1); then
      printf '%s\n' "$listing" | awk 'NF>=5 {
        addr=$4; port=addr; sub(/^.*:/,"",port); sub(/:[^:]+$/,"",addr);
        pid="-"; app="-";
        if (match($0,/pid=[0-9]+/)) pid=substr($0,RSTART+4,RLENGTH-4);
        if (match($0,/"[^"]+"/)) app=substr($0,RSTART+1,RLENGTH-2);
        printf "port\t%s\t%s\t%s\t%s\n",port,addr,pid,app
      }'
    else unavailable ports "$listing"; fi
    if ! command -v systemctl >/dev/null; then
      printf 'notice\tservices\tmissing\n'
    elif listing=$(systemctl list-units --type=service --all --plain --no-legend --no-pager 2>&1); then
      printf '%s\n' "$listing" | awk '$1~/\.service$/ {name=$1; sub(/\.service$/,"",name); printf "service\t%s\t%s\t%s\n",name,$3,$4}'
    else unavailable services "$listing"; fi ;;
  Darwin)
    if ! command -v lsof >/dev/null; then
      printf 'notice\tports\tmissing\n'
    elif listing=$(lsof -nP -iTCP -sTCP:LISTEN -Fpcn 2>&1); then
      printf '%s\n' "$listing" | awk '/^p/{pid=substr($0,2)} /^c/{app=substr($0,2)} /^n/{addr=substr($0,2);port=addr;sub(/^.*:/,"",port);sub(/:[^:]+$/,"",addr);printf "port\t%s\t%s\t%s\t%s\n",port,addr,pid,app}'
    else unavailable ports "$listing"; fi
    if listing=$(launchctl list 2>&1); then
      printf '%s\n' "$listing" | awk 'NR>1 && NF>=3 {printf "service\t%s\t%s\t%s\n",$3,($1=="-"?"inactive":"active"),$1}'
    else unavailable services "$listing"; fi ;;
  *) exit 2 ;;
esac
if ! command -v docker >/dev/null; then
  printf 'notice\tdocker\tmissing\n'
elif listing=$(docker ps -a --format '{{.Names}}\t{{.Image}}\t{{.State}}\t{{.Status}}' 2>&1); then
  printf '%s\n' "$listing" | awk -F '\t' 'NF==4 {print "container\t" $0}'
else unavailable docker "$listing"; fi
printf 'done\n'
