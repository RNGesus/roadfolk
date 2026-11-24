#!/usr/bin/env bash
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

for program in cargo tigervncserver websockify; do
    if ! command -v "$program" >/dev/null; then
        printf 'Missing %s. See the remote play setup in README.md.\n' "$program" >&2
        exit 1
    fi
done
if [[ ! -f /usr/share/novnc/vnc.html ]]; then
    printf 'Missing noVNC. Install the Debian novnc package.\n' >&2
    exit 1
fi

# The repository's mise config is for sprite tools. Use the installed Rust toolchain.
MISE_IGNORED_CONFIG_PATHS="$PWD/mise.toml${MISE_IGNORED_CONFIG_PATHS:+:$MISE_IGNORED_CONFIG_PATHS}" \
    cargo build --locked --release -p roadfolk --target-dir target

size=${ROADFOLK_REMOTE_SIZE:-1024x640}
umask 077
session_dir=$(mktemp -d /tmp/roadfolk.XXXXXXXX)
vnc_socket=$session_dir/vnc.sock
web_socket=$session_dir/web.sock
pids=()

# Bash invokes this function through the EXIT trap.
# shellcheck disable=SC2329
cleanup() {
    if ((${#pids[@]})); then
        kill "${pids[@]}" 2>/dev/null || true
        wait "${pids[@]}" 2>/dev/null || true
    fi
    rm -rf -- "$session_dir"
}
trap 'cleanup' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
trap 'exit 129' HUP

touch "$session_dir/Xauthority"
LIBGL_ALWAYS_SOFTWARE=1 LP_NUM_THREADS="${LP_NUM_THREADS:-4}" XAUTHORITY="$session_dir/Xauthority" \
    tigervncserver -fg -autokill yes -geometry "$size" -depth 24 -nolisten tcp \
    -localhost yes -rfbport -1 -rfbunixpath "$vnc_socket" -SecurityTypes None \
    -AcceptCutText=0 -SendCutText=0 -xstartup "$PWD/target/release/roadfolk" \
    -- --size "$size" --max-fps 30 "$@" &
pids+=("$!")

# ROADFOLK_REMOTE_PORT serves the viewer on that localhost TCP port (for an editor's preview pane or
# your own port forward) instead of a private socket. Anyone who can log in to this host can reach a
# localhost port, so only use it on a host you don't share.
port=${ROADFOLK_REMOTE_PORT:-}
if [[ -n $port ]]; then
    websockify --web=/usr/share/novnc --unix-target="$vnc_socket" "127.0.0.1:$port" &
else
    websockify --web=/usr/share/novnc --unix-listen="$web_socket" --unix-target="$vnc_socket" &
fi
pids+=("$!")

viewer_ready() {
    if [[ -n $port ]]; then
        (exec 3<>"/dev/tcp/127.0.0.1/$port") 2>/dev/null
    else
        [[ -S $web_socket ]]
    fi
}

for ((attempt = 0; attempt < 100; attempt++)); do
    if [[ -S $vnc_socket ]] && viewer_ready; then
        if [[ -n $port ]]; then
            printf '\nRoadfolk is ready: http://127.0.0.1:%s/vnc.html?autoconnect=true&resize=scale\n' "$port"
        else
            printf '\nOn your computer, open an SSH tunnel to this session:\n\n'
            printf '  ssh -N -o ExitOnForwardFailure=yes -L 127.0.0.1:6080:%s %s@%s\n\n' \
                "$web_socket" "$(id -un)" "$(hostname)"
            printf 'Then open http://127.0.0.1:6080/vnc.html?autoconnect=true&resize=scale\n'
        fi
        printf 'Press Ctrl+C here to stop Roadfolk and the viewer.\n\n'
        wait -n "${pids[@]}"
        exit
    fi
    kill -0 "${pids[@]}" 2>/dev/null || exit 1
    sleep 0.1
done

printf 'Timed out waiting for the Roadfolk remote session.\n' >&2
exit 1
