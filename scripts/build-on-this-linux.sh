#!/usr/bin/env bash
# Compiles on this Linux computer what takes GitHub's machines longest: the trial in a browser
# (.github/workflows/trial.yml) and the two Windows builds (release.yml). Everything else, the
# signing and the deployment too, stays on GitHub's machines.
#
#   scripts/build-on-this-linux.sh trial [--of <tag>]  the Trial workflow, compiled here: of what is
#                                                      checked out, or of a version's tag
#   scripts/build-on-this-linux.sh release [--draft]   the Release workflow, its Windows builds here
#   scripts/build-on-this-linux.sh windows             only the two Windows machines, for a Release
#                                                      workflow that scripts/release-on-this-mac.sh
#                                                      starts: prints what to give it, and waits
#   scripts/build-on-this-linux.sh prepare             once, and every 80 days: installs the Windows
#                                                      that the machines are copies of
#   scripts/build-on-this-linux.sh shell trial         a machine and no runner, to try something in:
#   scripts/build-on-this-linux.sh shell windows       a shell, or the commands on standard input
#
#   --ref <branch>    another branch than the one releases are made from
#
# For each job it starts a fresh machine, registers a runner in it that takes one job, starts the
# workflow, waits, and deletes the machine, also when it is interrupted. The trial's machine is a
# container; a Windows one is a virtual machine (QEMU, in a container) whose disk is a copy on write
# of the one prepared. The commit built is the one on GitHub, which must be the one checked out here.
#
# The repository is public, and GitHub advises against runners of one's own there: a stranger's pull
# request can name one in its workflow and run on it. So, as in scripts/release-on-this-mac.sh:
# - no runner is online but while something builds, and it takes one job;
# - its only label is random and made for this job. Nobody can name it before the job is queued,
#   and the runner, already waiting, takes that job at once. Should another get in first, the
#   machine is deleted;
# - a machine gets nothing of this computer: no folder, no Docker, no key, no token, no privilege.
#   Its network is another container's, which lets out only what goes to the internet: not to this
#   computer, its networks (Tailscale's too) or its other containers. The machine can't change that.
#
# Needs an ARM computer with /dev/kvm and with Docker, open to this account, gh signed in as an owner
# of the repository, 60 GB of disk, and 56 GB of memory for the two Windows machines.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"

# Ubuntu as GitHub's ubuntu-24.04 has it, by digest.
UBUNTU=ubuntu@sha256:541f4bc68ba6724c7bbf055e3f8e9fd1be134f690a5521a22e7904249ed82f09
# Installs Windows by itself, and has the QEMU the copies run in (github.com/dockur/windows-arm).
WINDOWS=docker.io/dockurr/windows-arm@sha256:f40126740da2101b47bc3c94b79f901066764dc9616256039d7480275152ab64
# Microsoft's evaluation of Windows 11 Enterprise for ARM, which runs for 90 days.
ISO=https://software-static.download.prss.microsoft.com/dbazure/888969d5-f34g-4e03-ac9d-1f9786c66749/26100.1.240331-1435.ge_release_CLIENTENTERPRISEEVAL_OEMRET_A64FRE_en-us.iso
ISO_SUM=dad633276073f14f3e0373ef7e787569e216d54942ce522b39451c8f2d38ad43
DAYS=80
SSHD=https://github.com/PowerShell/Win32-OpenSSH/releases/download/10.4.0.0p1-Preview/OpenSSH-ARM64.zip
SSHD_SUM=d2b1928225479fec9e0c938f527fdb5ed676446cca1bbcc5af84aca1f272842e
GIT=https://github.com/git-for-windows/git/releases/download/v2.56.1.windows.2/Git-2.56.1.2-arm64.exe
GIT_SUM=5ff5bb442ad5cfead030b4a3e490dc7e7d74b83f3a6b1ed85c8e66529c36cbff
RUSTUP=https://static.rust-lang.org/rustup/archive/1.29.4/aarch64-unknown-linux-gnu/rustup-init
RUSTUP_SUM=62688ed6e38d7331725d3d7d6029811188350be85d74f07f6edf22929a8a9125
TRIAL_MEMORY=32 # GB
WINDOWS_MEMORY=24
# A machine whose script was killed ends by itself.
LIFE=6h

say() { echo "==> $*" >&2; }
die() {
  echo "build-on-this-linux.sh: $*" >&2
  exit 1
}
usage() {
  sed -n '6,17s/^# \{0,1\}//p' "$0" >&2
  exit 2
}

command=${1:-}
shift || true
# Ours has the product's name, as the machines have (AGENTS.md, "Naming").
LOWER=$(. "$ROOT/scripts/brand.sh" && echo "$LOWER")
ref=$LOWER draft=false kind= of=
case "$command" in
  trial | release | windows | prepare) ;;
  shell)
    kind=${1:-}
    shift || true
    case "$kind" in trial | windows) ;; *) usage ;; esac
    ;;
  *) usage ;;
esac
while (($#)); do
  case "$command:$1" in
    release:--draft) draft=true ;;
    trial:--of)
      of=${2:?--of needs a tag}
      shift
      ;;
    trial:--ref | release:--ref | windows:--ref)
      ref=${2:?--ref needs a branch}
      shift
      ;;
    *) usage ;;
  esac
  shift
done

# ---- What it needs ----------------------------------------------------------

[ "$(uname -sm)" = "Linux aarch64" ] || die "This needs Linux on an ARM processor, as the Windows it starts is for ARM."
for tool in docker openssl python3 ssh ssh-keygen curl; do
  command -v $tool > /dev/null || die "$tool is missing."
done
docker info > /dev/null 2>&1 || die "Docker isn't running, or this account may not use it."
[ "$command:$kind" = shell:trial ] || [ "$command" = trial ] || [ -e /dev/kvm ] ||
  die "There is no /dev/kvm, which a virtual machine needs."

repo='' commit='' built='' me=''
case "$command" in
  trial | release | windows)
    command -v gh > /dev/null || die "gh is missing."
    # From origin, not gh's own guess, which can be the repository this one was forked from.
    repo=$(git remote get-url origin | sed -E 's#^(git@|ssh://git@|https://)github\.com[:/]##; s#\.git$##')
    [[ "$repo" =~ ^[A-Za-z0-9._-]+/[A-Za-z0-9._-]+$ ]] || die "origin isn't a repository on GitHub."
    [ "$(gh api "repos/$repo" --jq .permissions.admin)" = true ] || die "gh isn't signed in as an owner of $repo: gh auth login"
    me=$(gh api user --jq .login)
    commit=$(gh api "repos/$repo/git/ref/heads/$ref" --jq .object.sha) || die "GitHub has no branch $ref."
    [ "$(git rev-parse HEAD)" = "$commit" ] || die "$ref on GitHub is at ${commit:0:8}, and this checkout at $(git rev-parse --short=8 HEAD): the workflow builds what is on GitHub."
    built=$commit
    [ -z "$of" ] || built=$(gh api "repos/$repo/commits/$of" --jq .sha) || die "GitHub has no $of."
    ;;
esac

# ---- What it leaves behind: nothing -----------------------------------------

# The machines, by number. A machine's name is its containers', its runner's and the label's.
machines=() builds=() kinds=() runners=() listeners=()
run='' finished='' volume='' server=''
keys=$(mktemp -d) # the key to the Windows machines, while this runs
add_machine() {
  machines+=("$LOWER-build-$(openssl rand -hex 8)")
  kinds+=("$1") builds+=("$2") runners+=('') listeners+=('')
}
delete_machine() {
  local m=$1 vm=${machines[$1]}
  [ -n "$vm" ] || return 0
  [ -z "$(docker ps -aq --filter "name=$vm" 2> /dev/null)" ] || say "Deleting the machine for ${builds[$m]}"
  docker rm -f -v "$vm" "$vm-net" > /dev/null 2>&1 || true
  docker network rm "$vm" > /dev/null 2>&1 || true
  [ -z "$(docker ps -aq --filter "name=$vm" 2> /dev/null)" ] || echo "Delete it by hand: docker rm -f $vm $vm-net" >&2
  # One that took its job is gone already.
  [ -z "${runners[$m]}" ] || gh api -X DELETE "repos/$repo/actions/runners/${runners[$m]}" > /dev/null 2>&1 || true
  machines[$m]='' runners[$m]=''
}
cleanup() {
  local status=$? m
  trap - EXIT
  trap '' HUP INT TERM # a second Ctrl-C doesn't stop the tidying
  if [ -n "$run" ] && [ -z "$finished" ] && [ "$(gh api "repos/$repo/actions/runs/$run" --jq .status 2> /dev/null)" != completed ]; then
    # Else the job waits a day for a runner, and the next run waits for it.
    say "Cancelling the workflow's run"
    gh run cancel "$run" --repo "$repo" >&2 || echo "Cancel it by hand: https://github.com/$repo/actions/runs/$run" >&2
  fi
  for ((m = 0; m < ${#machines[@]}; m++)); do delete_machine "$m"; done
  [ -z "$volume" ] || docker volume rm "$volume" > /dev/null 2>&1 || echo "Delete it by hand: docker volume rm $volume" >&2
  [ -z "$server" ] || kill "$server" 2> /dev/null || true
  rm -f "$keys/key" "$keys/key.pub" "$keys/known_hosts" "$keys/install.bat" "$keys/install.ps1"
  rmdir "$keys"
  exit "$status"
}
trap cleanup EXIT
trap 'exit 130' HUP INT TERM

# ---- Windows ----------------------------------------------------------------

# The fast processors in as many parts as asked: "5,6,7,8,9 15,16,17,18,19". A virtual machine must
# keep to one kind of them, and a linker, which uses one, is done in half the time on these.
fast_cores() {
  python3 -I - "$1" << 'PY'
import os, sys
def speed(n):
    try:
        with open(f"/sys/devices/system/cpu/cpu{n}/cpufreq/cpuinfo_max_freq") as f:
            return int(f.read())
    except OSError:
        return 0
cores = sorted(os.sched_getaffinity(0))
top = max(map(speed, cores))
fast = [n for n in cores if speed(n) == top]
parts = int(sys.argv[1])
size = len(fast) // parts
print(*(",".join(map(str, fast[i * size : (i + 1) * size])) for i in range(parts)))
PY
}

# in_windows <container> <command> [<ssh's options>]: over SSH, from inside the container it runs in, so nothing
# listens on this computer. windows_ssh is where it answers in there. Its shell is PowerShell.
windows_ssh="127.0.0.1 2222" trust=yes
in_windows() {
  ssh -F /dev/null -i "$keys/key" -l builder -o IdentitiesOnly=yes -o BatchMode=yes -o LogLevel=ERROR \
    -o ProxyCommand="docker exec -i $1 nc $windows_ssh" -o HostKeyAlias=windows -o ConnectTimeout=10 \
    -o UserKnownHostsFile="$keys/known_hosts" -o StrictHostKeyChecking=$trust -o ServerAliveInterval=30 \
    "${@:3}" windows "$2"
}
# run_in_windows <container> <name>: the PowerShell on standard input (40 KB at most), by way of a
# file, as a command line there has an end. It goes there as one line: after more than 4 KB of
# several, PowerShell waits for ever for the end.
run_in_windows() {
  { base64 -w 0 && echo; } |
    in_windows "$1" "[IO.File]::WriteAllBytes('C:\\$2.ps1', [Convert]::FromBase64String([Console]::In.ReadLine()))" &&
    in_windows "$1" "powershell -NoProfile -ExecutionPolicy Bypass -File C:\\$2.ps1; exit \$LASTEXITCODE" < /dev/null
}
wait_for_windows() { # <container> <minutes>
  local until=$((SECONDS + $2 * 60))
  while ! in_windows "$1" 'exit 0' > /dev/null 2>&1 < /dev/null; do
    [ "$(docker inspect -f '{{.State.Running}}' "$1" 2> /dev/null)" = true ] || die "Windows stopped: $(docker logs --tail 5 "$1" 2>&1)"
    [ $SECONDS -lt $until ] || die "Windows didn't answer in $2 minutes."
    sleep 1
  done
}

get() { # <address> <sha256> <file>, if it isn't there already
  [ -f "$3" ] && echo "$2  $3" | sha256sum --check --status - && return
  say "Downloading $(basename "$3")"
  curl -fL --progress-bar --retry 5 --retry-all-errors -o "$3" "$1"
  echo "$2  $3" | sha256sum --check --quiet - || die "$1 isn't the file expected."
}

# The disk is a Docker volume, labelled with when it was made: "<seconds> <name>", the newest first.
windows_volumes() {
  docker volume ls --filter "label=$LOWER-build-windows" --format "{{.Label \"$LOWER-build-windows\"}} {{.Name}}" | sort -rn
}

prepare() {
  local vm i old started=$SECONDS downloads=${XDG_CACHE_HOME:-$HOME/.cache}/$LOWER-build
  mkdir -p "$downloads"
  get "$ISO" "$ISO_SUM" "$downloads/windows.iso"
  get "$SSHD" "$SSHD_SUM" "$downloads/sshd.zip"
  get "$GIT" "$GIT_SUM" "$downloads/git.exe"
  ssh-keygen -q -t ed25519 -N '' -C "$LOWER-build" -f "$keys/key"
  # What Windows runs at the end of its installation: SSH, by that key alone.
  printf '@echo off\r\npowershell.exe -NoProfile -ExecutionPolicy Bypass -File C:\\OEM\\install.ps1\r\n' > "$keys/install.bat"
  cat > "$keys/install.ps1" << 'PS'
Expand-Archive C:\OEM\sshd.zip 'C:\Program Files' -Force
Rename-Item 'C:\Program Files\OpenSSH-ARM64' OpenSSH
& 'C:\Program Files\OpenSSH\install-sshd.ps1'
$dir = 'C:\ProgramData\ssh'
New-Item -ItemType Directory -Force $dir | Out-Null
Copy-Item C:\OEM\key.pub $dir\administrators_authorized_keys
icacls $dir\administrators_authorized_keys /inheritance:r /grant 'SYSTEM:F' /grant '*S-1-5-32-544:F'
# Its first start writes its settings.
Start-Service sshd; Start-Sleep 3; Stop-Service sshd
"PasswordAuthentication no`r`n" + (Get-Content -Raw $dir\sshd_config) | Set-Content $dir\sshd_config -Encoding ascii
New-ItemProperty HKLM:\SOFTWARE\OpenSSH -Name DefaultShell -Value 'C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe' -Force
New-NetFirewallRule -Name sshd -DisplayName sshd -Direction Inbound -Protocol TCP -LocalPort 22 -Action Allow -Profile Any
Set-Service sshd -StartupType Automatic
Start-Service sshd
PS
  add_machine windows "Windows' installation"
  vm=${machines[0]}
  old=$(windows_volumes | cut -d ' ' -f 2)
  volume=$vm
  docker volume create --label "$LOWER-build-windows=$(date +%s)" "$volume" > /dev/null
  say "Installing Windows (about twenty minutes)"
  docker create --name "$vm" --stop-timeout 180 --cpuset-cpus "$(fast_cores 1)" \
    --device /dev/kvm --device /dev/net/tun --cap-add NET_ADMIN \
    -e RAM_SIZE=16G -e CPU_CORES=8 -e DISK_SIZE=80G -e IP=172.30.77.2 -e USERNAME=builder \
    -e PASSWORD="$(openssl rand -hex 12)" -v "$volume:/storage" -v "$downloads/windows.iso:/custom.iso:ro" "$WINDOWS" > /dev/null
  tar -c --transform 's,^,oem/,' -C "$keys" install.bat install.ps1 key.pub -C "$downloads" sshd.zip git.exe |
    docker cp -q - "$vm:/"
  docker start "$vm" > /dev/null
  windows_ssh="172.30.77.2 22" trust=accept-new
  wait_for_windows "$vm" 40
  say "Adding what builds: Microsoft's compilers, Git and rustup (about eight minutes)"
  run_in_windows "$vm" prepare << 'PS' >&2
$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'
# A copy of this runs for an hour: no updates, no index, and no scan of what the compiler writes.
tzutil /s UTC
New-Item -Force HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU | Out-Null
Set-ItemProperty HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU NoAutoUpdate 1
foreach ($s in 'wuauserv', 'WSearch', 'SysMain') {
  Stop-Service $s -ErrorAction SilentlyContinue
  Set-Service $s -StartupType Disabled -ErrorAction SilentlyContinue
}
Add-MpPreference -ExclusionPath C:\
Set-ItemProperty HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem LongPathsEnabled 1
# The runner starts the steps' PowerShell files.
Set-ItemProperty HKLM:\SOFTWARE\Microsoft\PowerShell\1\ShellIds\Microsoft.PowerShell ExecutionPolicy RemoteSigned
Set-Location C:\OEM
curl.exe -fsSL --retry 5 --retry-all-errors -o vs.exe https://aka.ms/vs/17/release/vs_BuildTools.exe
$s = Get-AuthenticodeSignature vs.exe
if ($s.Status -ne 'Valid' -or $s.SignerCertificate.Subject -notmatch 'O=Microsoft Corporation') { throw 'vs.exe is not signed by Microsoft' }
$parts = 'VC.Tools.ARM64', 'VC.Tools.x86.x64', 'Windows11SDK.26100', 'VC.Llvm.Clang' | % { '--add', "Microsoft.VisualStudio.Component.$_" }
$p = Start-Process .\vs.exe -Wait -PassThru -ArgumentList (@('--quiet', '--wait', '--norestart', '--nocache') + $parts)
if ($p.ExitCode -notin 0, 3010) { throw "Microsoft's installer ended with $($p.ExitCode)" }
$p = Start-Process .\git.exe -Wait -PassThru -ArgumentList '/VERYSILENT', '/NORESTART', '/SP-'
if ($p.ExitCode) { throw "Git's installer ended with $($p.ExitCode)" }
# Its bash before the one Windows has for its own Linux.
$path = [Environment]::GetEnvironmentVariable('Path', 'Machine')
[Environment]::SetEnvironmentVariable('Path', "C:\Program Files\Git\bin;$path", 'Machine')
$rustup = 'https://static.rust-lang.org/rustup/dist/aarch64-pc-windows-msvc/rustup-init.exe'
curl.exe -fsSL --retry 5 --retry-all-errors -o rustup-init.exe $rustup
$sum = ((curl.exe -fsSL --retry 5 "$rustup.sha256") -split ' ')[0]
if ($sum -ne (Get-FileHash rustup-init.exe).Hash) { throw 'rustup-init.exe: wrong checksum' }
$ErrorActionPreference = 'Continue' # it talks on standard error
cmd /c "rustup-init.exe -y -q --profile minimal --default-toolchain none 2>&1"
if ($LASTEXITCODE) { throw 'rustup-init.exe failed' }
Remove-Item vs.exe, git.exe, sshd.zip, rustup-init.exe
& 'C:\Program Files\Git\bin\bash.exe' -lc 'git --version && uname -m'
exit $LASTEXITCODE
PS
  say "Shutting it down"
  in_windows "$vm" 'shutdown /s /t 0' < /dev/null || true
  for ((i = 0; ; i++)); do
    [ "$(docker inspect -f '{{.State.Running}}' "$vm")" = true ] || break
    [ "$i" -lt 180 ] || die "Windows didn't shut down."
    sleep 1
  done
  # Its key and SSH's own beside the disk, for the machines to come. The key is last, and says that
  # the disk is finished.
  docker run --rm --network none -v "$volume:/windows" --entrypoint chmod "$WINDOWS" a+r /windows/data.img /windows/windows.rom /windows/windows.vars
  docker cp -q "$keys/known_hosts" "$vm:/storage/known_hosts"
  docker cp -q "$keys/key" "$vm:/storage/key"
  delete_machine 0
  say "Windows is ready, after $(((SECONDS - started) / 60)) minutes"
  volume=
  # The one before it, unless a machine still runs from it.
  # shellcheck disable=SC2086 # A list of names.
  [ -z "$old" ] || docker volume rm $old > /dev/null || true
}
if [ "$command" = prepare ]; then
  prepare
  exit
fi

# ---- The machines -----------------------------------------------------------

case "$command:$kind" in
  trial: | shell:trial) add_machine trial "the trial" ;;
  shell:windows) add_machine windows "Windows" ;;
  *)
    add_machine windows "Windows x64"
    add_machine windows "Windows ARM64"
    ;;
esac
needed=$TRIAL_MEMORY
if [ "${kinds[0]}" = windows ]; then
  needed=$(((WINDOWS_MEMORY + 4) * ${#machines[@]}))
  windows=''
  while read -r made volume_name; do
    docker run --rm --network none -v "$volume_name:/windows:ro" --entrypoint tar "$WINDOWS" -c -C /windows key known_hosts \
      2> /dev/null < /dev/null | tar -x -C "$keys" 2> /dev/null || continue
    windows=$volume_name
    break
  done < <(windows_volumes)
  [ -n "$windows" ] || die "There is no Windows to copy yet: $0 prepare"
  [ $((($(date +%s) - made) / 86400)) -lt $DAYS ] || die "The Windows it copies stops working 90 days after it was made: $0 prepare"
  read -ra cores <<< "$(fast_cores ${#machines[@]})"
fi
free=$(awk '/^MemAvailable:/ { print int($2 / 1048576) }' /proc/meminfo)
[ "$free" -ge "$needed" ] || die "This takes $needed GB of memory, and $free GB are free."

# Those of a script that was killed: their containers ended by themselves.
docker network prune -f --filter "label=$LOWER-build" --filter until=$LIFE > /dev/null
say "Getting the image of the machines ready"
image=$LOWER-build-machine
# What scripts/web.sh and GitHub's runner need; iptables is for the container that holds the network.
docker build -q -t "$image" - > /dev/null << DOCKERFILE
FROM $UBUNTU
RUN apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -qq -y --no-install-recommends \\
    build-essential ca-certificates clang curl git iptables jq libicu74 libssl3t64 llvm pkg-config python3 \\
    unzip xz-utils zstd
RUN useradd --create-home --shell /bin/bash builder
USER builder
WORKDIR /home/builder
ENV PATH=/home/builder/.cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
RUN curl -fsSL --retry 5 -o /tmp/rustup-init $RUSTUP \\
  && echo '$RUSTUP_SUM  /tmp/rustup-init' | sha256sum --check --quiet - \\
  && chmod +x /tmp/rustup-init \\
  && /tmp/rustup-init -y -q --no-modify-path --profile minimal --default-toolchain none
DOCKERFILE

# What isn't the internet, and this computer's own networks, should one of them have public addresses.
closed_addresses() {
  printf '%s\n' 0.0.0.0/8 10.0.0.0/8 100.64.0.0/10 127.0.0.0/8 169.254.0.0/16 172.16.0.0/12 192.0.0.0/24 \
    192.0.2.0/24 192.88.99.0/24 192.168.0.0/16 198.18.0.0/15 198.51.100.0/24 203.0.113.0/24 224.0.0.0/3
  ip -4 -o addr show scope global | awk '{ print $4 }'
}
# The network of a machine: a container that holds it, closes it and does nothing else. The machine's
# own container joins it, without the right to change it. There is no IPv6 in it.
start_network() {
  local vm=$1 address
  docker network create --label "$LOWER-build" "$vm" > /dev/null
  docker run -d --rm --init --name "$vm-net" --network "$vm" --dns 1.1.1.1 --dns 8.8.8.8 --dns-search . --user root \
    --cap-drop ALL --cap-add NET_ADMIN --security-opt no-new-privileges --memory 128m --pids-limit 32 \
    --sysctl net.ipv6.conf.all.disable_ipv6=1 --sysctl net.ipv6.conf.default.disable_ipv6=1 \
    "$image" sleep $LIFE > /dev/null
  {
    printf '%s\n' '*filter' ':INPUT DROP' ':FORWARD DROP' ':OUTPUT DROP' '-A INPUT -i lo -j ACCEPT' \
      '-A INPUT -m conntrack --ctstate ESTABLISHED,RELATED -j ACCEPT' '-A OUTPUT -o lo -j ACCEPT'
    for address in $(closed_addresses); do echo "-A OUTPUT -d $address -j REJECT"; done
    printf '%s\n' '-A OUTPUT -j ACCEPT' COMMIT
  } | docker exec -i "$vm-net" iptables-restore
}

# Starts a machine and waits until it answers.
start_machine() {
  local m=$1 vm=${machines[$1]}
  local common=(-d --rm --init --name "$vm" --network "container:$vm-net" --cap-drop ALL
    --security-opt no-new-privileges --cpu-shares 512)
  say "Starting a fresh machine for ${builds[$m]}"
  start_network "$vm"
  if [ "${kinds[$m]}" = trial ]; then
    docker run "${common[@]}" --memory ${TRIAL_MEMORY}g --memory-swap ${TRIAL_MEMORY}g --pids-limit 8192 \
      "$image" sleep $LIFE > /dev/null
    return
  fi
  # The same devices as at its installation. Its network is QEMU's own (user), which makes the
  # connections itself: they are this container's, and closed as they are. Its disk needs no care
  # (cache=unsafe), as it's thrown away.
  docker run "${common[@]}" --memory $((WINDOWS_MEMORY + 4))g --memory-swap $((WINDOWS_MEMORY + 4))g --pids-limit 1024 \
    --device /dev/kvm --user "65534:$(stat -c %g /dev/kvm)" --cpuset-cpus "${cores[$m]}" \
    -v "$windows:/windows:ro" --workdir /tmp --entrypoint sh "$WINDOWS" -ec '
cat /windows/windows.vars > vars
qemu-img create -q -f qcow2 -F raw -b /windows/data.img disk.qcow2
exec timeout "$1" qemu-system-aarch64 -nodefaults -display none -device ramfb \
  -machine virt,secure=off,gic-version=max,msi=gicv2m,dump-guest-core=off,accel=kvm -cpu host -smp "$2" -m "$3" \
  -drive file=/windows/windows.rom,if=pflash,unit=0,format=raw,readonly=on -drive file=vars,if=pflash,unit=1,format=raw \
  -fw_cfg name=opt/org.tianocore/UninstallMemAttrProtocol,string=y -rtc base=localtime \
  -object iothread,id=io -drive file=disk.qcow2,id=disk,format=qcow2,cache=unsafe,discard=unmap,detect-zeroes=unmap,if=none \
  -device virtio-scsi-pci,id=scsi,addr=0xa,iothread=io -device scsi-hd,drive=disk,bus=scsi.0,rotation_rate=1,bootindex=1 \
  -netdev user,id=net,ipv6=off,hostfwd=tcp:127.0.0.1:2222-:22 -device virtio-net-pci,netdev=net,romfile= \
  -device virtio-rng-pci' sh $LIFE "$(tr , '\n' <<< "${cores[$m]}" | wc -l)" ${WINDOWS_MEMORY}G > /dev/null
  wait_for_windows "$vm" 5
}

# fetch <machine> <address>...: what curl ends with there for each: 0, or why it couldn't.
fetch() {
  local m=$1 address urls=''
  shift
  for address in "$@"; do urls+=" -o NOWHERE '$address'"; done
  if [ "${kinds[$m]}" = trial ]; then
    docker exec "${machines[$m]}" bash -c "curl -s --parallel -m 5 -w '%{exitcode}\n' ${urls//NOWHERE//dev/null}"
  else
    in_windows "${machines[$m]}" "curl.exe -s --parallel -m 5 -w '%{exitcode}\n' ${urls//NOWHERE/NUL}" < /dev/null | tr -d '\r'
  fi || true
}
check_network() {
  local m=$1 i port address answers open=()
  say "Checking that it reaches GitHub, and not this computer"
  for ((i = 0; ; i++)); do
    [ "$(fetch "$m" https://api.github.com/zen)" != 0 ] || break
    [ "$i" -lt 20 ] || die "The machine has no internet."
    sleep 1
  done
  # A server on every address of this computer, for the moment it takes.
  coproc SERVER { exec timeout 5m python3 -I -c '
import http.server, socket
class Server(http.server.ThreadingHTTPServer):
    address_family = socket.AF_INET6
    def server_bind(self):
        self.socket.setsockopt(socket.IPPROTO_IPV6, socket.IPV6_V6ONLY, 0)
        super().server_bind()
class Answer(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(204)
        self.end_headers()
    def log_message(self, *_): pass
server = Server(("::", 0), Answer)
print(server.server_port, flush=True)
server.serve_forever()' 2> /dev/null; }
  server=$SERVER_PID
  read -r port <&"${SERVER[0]}"
  for address in $(ip -o addr show scope global | awk '{ sub("/.*", "", $4); print $3 == "inet6" ? "[" $4 "]" : $4 }'); do
    # One this computer itself can't reach it on says nothing.
    ! curl -s --noproxy '*' -o /dev/null -m 2 "http://$address:$port/" || open+=("http://$address:$port/")
  done
  [ ${#open[@]} -gt 0 ] || die "Couldn't check that the machine is kept from this computer."
  answers=$(fetch "$m" "${open[@]}")
  kill "$server"
  wait "$server" 2> /dev/null || true
  server=''
  # Refused (7) or no answer (28), for every one of them: anything else isn't a proof that it's closed.
  [ "$(grep -cxE '7|28' <<< "$answers")" = ${#open[@]} ] && [ "$(wc -l <<< "$answers")" = ${#open[@]} ] ||
    die "The machine can reach this computer, which it must not. Of ${open[*]}, curl says there: ${answers//$'\n'/ }"
}

# ---- GitHub's runner --------------------------------------------------------

add_runner() {
  local m=$1 vm=${machines[$1]} file tag asset digest runner jit i
  say "Adding the runner"
  file='linux-arm64-[0-9.]+\\.tar\\.gz'
  [ "${kinds[$m]}" = trial ] || file='win-arm64-[0-9.]+\\.zip'
  # The current one: GitHub turns old ones away.
  read -r tag asset digest < <(gh api repos/actions/runner/releases/latest \
    --jq ".tag_name as \$t | .assets[] | select(.name | test(\"^actions-runner-$file\$\")) | [\$t, .name, (.digest | ltrimstr(\"sha256:\"))] | join(\" \")") || true
  [[ "${digest:-}" =~ ^[0-9a-f]{64}$ ]] || die "Couldn't find GitHub's current runner."
  runner_url=https://github.com/actions/runner/releases/download/$tag/$asset
  if [ "${kinds[$m]}" = trial ]; then
    docker exec "$vm" bash -ec "mkdir runner && cd runner
curl -fsSL --retry 5 -o ../runner.tar.gz '$runner_url'
echo '$digest  ../runner.tar.gz' | sha256sum --check --quiet -
tar xzf ../runner.tar.gz" >&2
  else
    run_in_windows "$vm" runner >&2 << PS
\$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory C:\\runner | Out-Null
Set-Location C:\\runner
curl.exe -fsSL --retry 5 -o C:\\runner.zip '$runner_url'
if ((Get-FileHash C:\\runner.zip).Hash -ne '$digest') { throw 'The runner has the wrong checksum' }
tar.exe -xf C:\\runner.zip
exit \$LASTEXITCODE
PS
  fi

  say "Registering the runner"
  read -r runner jit < <(gh api -X POST "repos/$repo/actions/runners/generate-jitconfig" \
    -f name="$vm" -F runner_group_id=1 -f "labels[]=$vm" --jq '"\(.runner.id) \(.encoded_jit_config)"') || true
  [ -n "${jit:-}" ] || die "GitHub didn't register the runner."
  runners[$m]=$runner
  start_runner "$m" "$jit" >&2 &
  listeners[$m]=$!
  for ((i = 0; ; i++)); do
    [ "$(gh api "repos/$repo/actions/runners/$runner" --jq .status 2> /dev/null)" != online ] || break
    kill -0 "${listeners[$m]}" 2> /dev/null || die "The runner stopped."
    [ "$i" -lt 60 ] || die "The runner didn't come online in two minutes."
    sleep 2
  done
}
# start_runner <machine> <its registration>: on standard input, as arguments show in ps here; there in
# the environment, which the runner takes it out of.
start_runner() {
  if [ "${kinds[$1]}" = trial ]; then
    docker exec -i "${machines[$1]}" bash -c \
      'cd runner && read -r jit && ACTIONS_RUNNER_INPUT_JITCONFIG=$jit exec ./run.sh' <<< "$2"
  else
    in_windows "${machines[$1]}" \
      'Set-Location C:\runner; $env:ACTIONS_RUNNER_INPUT_JITCONFIG = [Console]::In.ReadLine(); .\run.cmd; exit $LASTEXITCODE' <<< "$2"
  fi
}

for ((m = 0; m < ${#machines[@]}; m++)); do
  start_machine "$m"
  check_network "$m"
  [ "$command" = shell ] || add_runner "$m"
done

if [ "$command" = shell ]; then
  vm=${machines[0]}
  say "Ready, ${SECONDS} seconds after the start"
  case "$kind:$([ -t 0 ] && echo terminal)" in
    trial:terminal) docker exec -it "$vm" bash ;;
    trial:) docker exec -i "$vm" bash ;;
    windows:terminal) in_windows "$vm" powershell -tt ;;
    windows:) run_in_windows "$vm" commands ;;
  esac
  exit
fi

# ---- The workflow -----------------------------------------------------------

runs=repos/$repo/actions/runs
case "$command" in
  trial) workflow=trial.yml inputs=(-f "inputs[runner]=${machines[0]}" -f "inputs[of]=$built") ;;
  *)
    workflow=release.yml
    inputs=(-f "inputs[draft]=$draft" -f "inputs[windows_x64_runner]=${machines[0]}" -f "inputs[windows_arm64_runner]=${machines[1]}")
    ;;
esac
if [ "$command" = windows ]; then
  say "Waiting for a Release of ${commit:0:8} started by $me with these two (x64, arm64), as scripts/release-on-this-mac.sh does with:"
  echo "--windows ${machines[*]}"
else
  run=$(gh api -X POST "repos/$repo/actions/workflows/$workflow/dispatches" -f ref="$ref" "${inputs[@]}" \
    -F return_run_details=true --jq .workflow_run_id)
  [[ "$run" =~ ^[0-9]+$ ]] || { run='' && die "GitHub didn't say which run it started. If there is one, cancel it: https://github.com/$repo/actions"; }
  [ "$(gh api "$runs/$run" --jq .head_sha)" = "$commit" ] || die "$ref has moved on GitHub since this began."
  say "Building ${built:0:8}: https://github.com/$repo/actions/runs/$run"
fi

# For `windows`: the run that names our machine, started by this account from the same commit.
find_run() {
  local id
  for id in $(gh api "repos/$repo/actions/workflows/$workflow/runs?event=workflow_dispatch&head_sha=$commit&per_page=10" \
    --jq ".workflow_runs[] | select(.status != \"completed\" and .actor.login == \"$me\") | .id" 2> /dev/null); do
    if [ "$(gh api "$runs/$id/jobs?per_page=100" --jq "[.jobs[].labels[]] | index(\"${machines[0]}\") != null" 2> /dev/null)" = true ]; then
      run=$id
      say "It is https://github.com/$repo/actions/runs/$run"
      return
    fi
  done
}
# The job a machine's runner has in the run: "<status> <conclusion>", or nothing.
job_of() {
  [ -z "$run" ] || gh api "$runs/$run/jobs?per_page=100" \
    --jq ".jobs[] | select(.runner_name == \"${machines[$1]}\") | \"\(.status) \(.conclusion)\"" 2> /dev/null
}

left=${#machines[@]} strange=(0 0) gone=(0 0)
while [ "$left" -gt 0 ]; do
  sleep 10
  [ -n "$run" ] || find_run
  for ((m = 0; m < ${#machines[@]}; m++)); do
    [ -n "${machines[$m]}" ] || continue
    # A lookup that fails says nothing; the next one will.
    job=$(job_of "$m") || continue
    case "$job" in
      "completed success")
        say "Done: ${builds[$m]}"
        delete_machine "$m"
        left=$((left - 1))
        continue
        ;;
      completed*) die "${builds[$m]} ended as ${job#completed }: https://github.com/$repo/actions/runs/$run" ;;
      "")
        if [ "$(gh api "repos/$repo/actions/runners/${runners[$m]}" --jq .busy 2> /dev/null)" = true ]; then
          # Twice, as a job's runner can show a moment late.
          strange[$m]=$((${strange[$m]} + 1))
          [ "${strange[$m]}" -lt 2 ] || die "A runner took a job that isn't this run's. Look at who asked for it before trying again."
        fi
        [ -z "$run" ] || [ "$(gh api "$runs/$run" --jq .status 2> /dev/null)" != completed ] ||
          die "The workflow ended before ${builds[$m]}: https://github.com/$repo/actions/runs/$run"
        ;;
    esac
    # GitHub can show the job as running for a moment after its runner has gone.
    kill -0 "${listeners[$m]}" 2> /dev/null || gone[$m]=$((${gone[$m]} + 1))
    [ "${gone[$m]}" -lt 6 ] || die "The runner for ${builds[$m]} stopped before its job was done."
  done
done
finished=1
say "What is compiled here is done. The rest goes on at GitHub: https://github.com/$repo/actions/runs/$run"
