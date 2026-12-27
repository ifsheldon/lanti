#!/usr/bin/env bash
# Runs the macOS part of the Release workflow on this Mac: the build, the signing and the check of
# what was signed, for GitHub is often out of Macs (.github/workflows/release.yml). Everything else
# stays on GitHub's machines, or has Windows compiled where scripts/build-on-this-linux.sh waits for it.
#
#   scripts/release-on-this-mac.sh            builds and checks only
#   scripts/release-on-this-mac.sh --draft    then signs, and leaves a draft release
#   --windows <x64 label> <arm64 label>       with either: the labels `build-on-this-linux.sh windows` printed
#
# It starts a fresh virtual machine (Tart), registers a runner in it that takes one job, starts the
# workflow, waits for the macOS build and deletes the machine, also when it is interrupted. With
# --draft the signing and the check get a machine of their own each, so what was built never runs
# where the keys are. The commit built is the one on GitHub, which must be the one checked out here.
#
# The repository is public, and GitHub advises against runners of one's own there: a stranger's pull
# request can name one in its workflow and run on it. So:
# - no runner is online but while a release builds, and it takes one job;
# - its only label is random and made for this job. Nobody can name it before the job is queued,
#   and the runner, already waiting, takes that job at once. Should another get in first, the
#   machine is deleted;
# - a machine gets nothing of this Mac: no shared folder, no clipboard, no key, and no way into this
#   Mac or its networks (Softnet lets out only what goes to the internet, and DNS). Apple's keys go
#   from GitHub to the signing's machine, as they would to one of GitHub's, and are deleted with it.
#
# Needs, once (it says what is missing, and installs nothing here by itself):
#   brew install openai/tools/softnet openai/tools/tart
#                                      both named: Homebrew trusts only what is. Softnet must be
#                                      setuid root to filter
#   tart pull <IMAGE>                  about 70 GB to download and up to 140 GB on the disk
#   gh auth login                      as an owner of the repository
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"

# macOS 26 with Xcode 26.5, by digest, so it changes only by a commit. The build goes by Xcode's
# SDK, which decides how macOS draws the app: keep its major version that of the workflow's
# macos-26 machine (26.6, of which there is no image).
IMAGE=ghcr.io/cirruslabs/macos-tahoe-xcode@sha256:923c98d32e40ffadb6e6815a9722124b7a57bdf7d7763a708a2b28d1970831bd
CPUS=8
MEMORY=32768 # MB: two LTO links, one after the other
# The signing compiles nothing, and waits beside the build.
SIGN_CPUS=4
SIGN_MEMORY=8192
# Ours has the product's name (AGENTS.md, "Naming").
BRANCH=$(. "$ROOT/scripts/brand.sh" && echo "$LOWER")
WORKFLOW=release.yml

die() {
  echo "release-on-this-mac.sh: $*" >&2
  exit 1
}
say() { echo "==> $*" >&2; }

draft=false windows_x64= windows_arm64=
while [ $# -gt 0 ]; do
  case "$1" in
    --draft) draft=true && shift ;;
    --windows)
      [ $# -ge 3 ] && [ -n "$2" ] && [ -n "$3" ] || die "--windows needs two labels, x64's and arm64's"
      windows_x64=$2 windows_arm64=$3 && shift 3 ;;
    *)
      echo "usage: $0 [--draft] [--windows <x64 label> <arm64 label>]" >&2
      exit 2
      ;;
  esac
done

# ---- What it needs ----------------------------------------------------------

[ "$(uname -sm)" = "Darwin arm64" ] || die "This needs a Mac with Apple silicon."
command -v gh > /dev/null || die "gh is missing: brew install gh"
command -v tart > /dev/null || die "Tart is missing: brew install openai/tools/softnet openai/tools/tart"
command -v softnet > /dev/null || die "Softnet is missing: brew install openai/tools/softnet"
# Tart sets this itself only when it runs in the foreground of a terminal; brew upgrade undoes it.
softnet=$(realpath "$(command -v softnet)")
[ -u "$softnet" ] && [ "$(stat -f %u "$softnet")" = 0 ] ||
  die "Softnet can't filter the network until it runs as root: sudo chown root '$softnet' && sudo chmod u+s '$softnet'"
tart list --source oci --quiet | grep -qxF "$IMAGE" || die "The machine's image isn't here (about 70 GB to download): tart pull $IMAGE"

# From origin, not gh's own guess, which can be the repository this one was forked from.
repo=$(git remote get-url origin | sed -E 's#^(git@|ssh://git@|https://)github\.com[:/]##; s#\.git$##')
[[ "$repo" =~ ^[A-Za-z0-9._-]+/[A-Za-z0-9._-]+$ ]] || die "origin isn't a repository on GitHub."
[ "$(gh api "repos/$repo" --jq .permissions.admin)" = true ] || die "gh isn't signed in as an owner of $repo: gh auth login"
commit=$(gh api "repos/$repo/git/ref/heads/$BRANCH" --jq .object.sha)
[ "$(git rev-parse HEAD)" = "$commit" ] || die "$BRANCH on GitHub is at ${commit:0:8}, and this checkout at $(git rev-parse --short=8 HEAD): the workflow builds what is on GitHub."

# ---- What it leaves behind: nothing -----------------------------------------

name() { echo "$BRANCH-release-$(openssl rand -hex 8)"; } # a machine's, its runner's and the label's
# The machines, by number. macOS lets two run at a time.
BUILD=0 SIGN=1 CHECK=2
what=(build signing check)
vms=("$(name)" "$(name)" "$(name)")
runners=("" "" "") listeners=("" "" "") pids=("" "" "")
run= finished=
delete_machine() {
  local m=$1 vm=${vms[$1]}
  if tart list --source local --quiet | grep -qxF "$vm"; then
    say "Deleting the ${what[$m]}'s machine"
    tart stop --timeout 10 "$vm" > /dev/null 2>&1 || true
    tart delete "$vm" >&2 || echo "Delete it by hand: tart delete $vm" >&2
  fi
  # One that took its job is gone already.
  [ -z "${runners[$m]}" ] || gh api -X DELETE "repos/$repo/actions/runners/${runners[$m]}" > /dev/null 2>&1 || true
  runners[$m]=
  # Now, not at the end: by then another program can have one of these numbers.
  # shellcheck disable=SC2086 # A list of numbers.
  [ -z "${pids[$m]}" ] || kill ${pids[$m]} 2> /dev/null || true
  pids[$m]=
}
cleanup() {
  local status=$?
  trap - EXIT
  trap '' HUP INT TERM # a second Ctrl-C doesn't stop the tidying
  if [ -n "$run" ] && [ -z "$finished" ]; then
    # Else the job waits a day for a runner, and the next release waits for it.
    say "Cancelling the workflow's run"
    gh run cancel "$run" --repo "$repo" >&2 || echo "Cancel it by hand: https://github.com/$repo/actions/runs/$run" >&2
  fi
  for m in $BUILD $SIGN $CHECK; do delete_machine "$m"; done
  exit "$status"
}
trap cleanup EXIT
trap 'exit 130' HUP INT TERM

in_vm() { tart exec "$1" /bin/zsh -lc "$2"; }

# ---- The machine ------------------------------------------------------------

caffeinate -i -w $$ & # it ends with this script
pmset -g batt | grep -q "AC Power" || say "On battery: closing the lid stops the build"

# Starts a machine with a runner that waits for the job naming it.
start_machine() {
  local m=$1 vm=${vms[$1]} cpus=$CPUS memory=$MEMORY i machine port open tried address answer tag asset digest runner jit
  [ "$m" != "$SIGN" ] || cpus=$SIGN_CPUS memory=$SIGN_MEMORY
  say "Starting a fresh machine for the ${what[$m]}"
  # Tart otherwise makes room by deleting images it hasn't used for a while, other projects' too.
  TART_NO_AUTO_PRUNE=1 tart clone "$IMAGE" "$vm"
  tart set "$vm" --cpu "$cpus" --memory "$memory" --random-mac --random-serial
  # @host is this Mac. Its DNS is the machine's only one. Private networks, Tailscale's too, are
  # closed without a rule, and IPv6 altogether.
  tart run "$vm" --no-graphics --no-audio --no-clipboard --no-usb-accessories \
    --net-softnet-block="@host" \
    --net-softnet-allow="out proto udp @host port 53,out proto tcp @host port 53" &
  machine=$!
  pids[$m]="${pids[$m]} $machine"
  for ((i = 0; ; i++)); do
    tart exec "$vm" /usr/bin/true > /dev/null 2>&1 && break
    kill -0 "$machine" 2> /dev/null || die "The machine didn't start."
    [ "$i" -lt 90 ] || die "The machine didn't answer in three minutes."
    sleep 2
  done

  say "Checking that it reaches GitHub, and not this Mac"
  in_vm "$vm" 'for i in {1..30}; do curl -fsS -m 5 -o /dev/null https://api.github.com/zen && exit 0; sleep 2; done; exit 1' 2> /dev/null ||
    die "The machine has no internet."
  port=$((20000 + RANDOM % 20000))
  nc -lk "$port" < /dev/null > /dev/null 2>&1 &
  open=$!
  pids[$m]="${pids[$m]} $open"
  sleep 1
  tried=0
  for address in $(ifconfig | awk '$1 == "inet" && $2 !~ /^127\./ { print $2 }'); do
    # An address this Mac itself can't reach the port on says nothing.
    nc -z -G 2 "$address" "$port" > /dev/null 2>&1 || continue
    tried=$((tried + 1))
    # The answer is printed: a failure of tart exec must not read as "closed".
    answer=$(in_vm "$vm" "nc -z -G 2 $address $port > /dev/null 2>&1 && echo open || echo closed")
    [ "$answer" = closed ] || die "The machine can reach this Mac at $address, which it must not."
  done
  kill "$open"
  [ "$tried" -gt 0 ] || die "Couldn't check that the machine is kept from this Mac."

  if [ "$m" != "$SIGN" ]; then
    say "Adding Rust"
    # The image has no rustup. Python is for scripts/third-party-notices.py (tomllib, 3.11), which
    # Xcode's is too old for.
    in_vm "$vm" "set -e
curl -fsSL https://sh.rustup.rs | sh -s -- -y -q --profile minimal --default-toolchain none
python3 -c 'import tomllib' 2> /dev/null || brew install python" >&2
  fi

  say "Adding the runner"
  # The image's is too old: GitHub turns old ones away.
  read -r tag asset digest < <(gh api repos/actions/runner/releases/latest \
    --jq '.tag_name as $t | .assets[] | select(.name | test("^actions-runner-osx-arm64-[0-9.]+\\.tar\\.gz$")) | [$t, .name, (.digest | ltrimstr("sha256:"))] | join(" ")') || true
  [[ "${digest:-}" =~ ^[0-9a-f]{64}$ ]] || die "Couldn't find GitHub's current runner."
  in_vm "$vm" "set -e
mkdir -p ~/runner && cd ~/runner
curl -fsSL -o runner.tar.gz 'https://github.com/actions/runner/releases/download/$tag/$asset'
echo '$digest  runner.tar.gz' | shasum -a 256 -c -
tar xzf runner.tar.gz && rm runner.tar.gz" >&2

  say "Registering the runner"
  read -r runner jit < <(gh api -X POST "repos/$repo/actions/runners/generate-jitconfig" \
    -f name="$vm" -F runner_group_id=1 -f "labels[]=$vm" --jq '"\(.runner.id) \(.encoded_jit_config)"') || true
  [ -n "${jit:-}" ] || die "GitHub didn't register the runner."
  runners[$m]=$runner
  # On standard input: arguments show in ps.
  tart exec -i "$vm" /bin/zsh -lc 'export PATH="$HOME/.cargo/bin:$PATH"; cd ~/runner && read -r jit && exec ./run.sh --jitconfig "$jit"' <<< "$jit" >&2 &
  listeners[$m]=$!
  pids[$m]="${pids[$m]} ${listeners[$m]}"
  for ((i = 0; ; i++)); do
    [ "$(gh api "repos/$repo/actions/runners/$runner" --jq .status 2> /dev/null)" != online ] || break
    kill -0 "${listeners[$m]}" 2> /dev/null || die "The runner stopped."
    [ "$i" -lt 30 ] || die "The runner didn't come online in a minute."
    sleep 2
  done
}

# ---- The workflow -----------------------------------------------------------

start_machine $BUILD
# Before the workflow, as its job shows the label as soon as the build is done.
if $draft; then start_machine $SIGN; fi

run=$(gh api -X POST "repos/$repo/actions/workflows/$WORKFLOW/dispatches" \
  -f ref="$BRANCH" -f "inputs[draft]=$draft" -f "inputs[macos_runner]=${vms[$BUILD]}" \
  -f "inputs[macos_sign_runner]=${vms[$SIGN]}" -f "inputs[macos_check_runner]=${vms[$CHECK]}" \
  -f "inputs[windows_x64_runner]=$windows_x64" -f "inputs[windows_arm64_runner]=$windows_arm64" \
  -F return_run_details=true --jq .workflow_run_id)
[[ "$run" =~ ^[0-9]+$ ]] || { run= && die "GitHub didn't say which run it started. If there is one, cancel it: https://github.com/$repo/actions"; }
url="https://github.com/$repo/actions/runs/$run"
say "Building ${commit:0:8}: $url"

# The job a machine's runner has, in the run just started: "<status> <conclusion>", or nothing.
ours() {
  gh api "repos/$repo/actions/runs/$run/jobs?per_page=100" \
    --jq ".jobs[] | select(.runner_name == \"${vms[$1]}\") | \"\(.status) \(.conclusion)\"" 2> /dev/null
}

# Waits until a machine's runner has done its job. The other machine's runner may be waiting for its
# own meanwhile, and is watched too.
strange=(0 0 0)
wait_for() {
  local m=$1 job i
  while kill -0 "${listeners[$m]}" 2> /dev/null; do
    sleep 10
    for i in $BUILD $SIGN $CHECK; do
      [ -n "${runners[$i]}" ] || continue
      # A lookup that fails says nothing; the next one will.
      job=$(ours "$i") || continue
      if [ -z "$job" ] && [ "$(gh api "repos/$repo/actions/runners/${runners[$i]}" --jq .busy 2> /dev/null)" = true ]; then
        # Twice, as a job's runner can show a moment late.
        strange[$i]=$((${strange[$i]} + 1))
        [ "${strange[$i]}" -lt 2 ] || die "A runner took a job that isn't this release's. Look at who asked for it before trying again."
      fi
    done
    job=$(ours "$m") || continue
    if [ -z "$job" ] && [ "$(gh api "repos/$repo/actions/runs/$run" --jq .status 2> /dev/null)" = completed ]; then
      finished=1
      die "The workflow ended before the macOS ${what[$m]}: $url"
    fi
  done
  # GitHub can show the job as running for a moment after its runner has gone.
  for ((i = 0; i < 12; i++)); do
    job=$(ours "$m") || job=
    case "$job" in
      "completed success") return ;;
      completed*)
        finished=1
        die "The macOS ${what[$m]} ended as ${job#completed }: $url"
        ;;
    esac
    sleep 5
  done
  die "The runner stopped before its job was done."
}

wait_for $BUILD
if $draft; then
  # The check starts once what was signed, on a machine that has neither built it nor held a key. This
  # one is started while it's signed: by the time the job shows its label, a runner is there to take it.
  say "The macOS build is done"
  delete_machine $BUILD
  start_machine $CHECK
  wait_for $SIGN
  say "The signing is done"
  delete_machine $SIGN
  wait_for $CHECK
fi
finished=1
say "The macOS part is done. The rest goes on at GitHub: $url"
