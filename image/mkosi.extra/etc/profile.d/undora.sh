# The prompt of Undora OS. To go back to the one of Debian: touch ~/.config/undora-plain-prompt
if [ -n "$BASH_VERSION" ] && [ -n "$PS1" ] && [ ! -e "$HOME/.config/undora-plain-prompt" ]; then
    __undora_started=
    __undora_before() {
        [ -n "$COMP_LINE" ] || [ -n "$__undora_started" ] || __undora_started=$EPOCHREALTIME
    }
    __undora_prompt() {
        local status=$? now=$EPOCHREALTIME time=0
        # Both numbers have six digits after the point, or after the comma of some languages.
        [ -z "$__undora_started" ] || time=$(( (${now/[.,]/} - ${__undora_started/[.,]/}) / 1000 ))
        PS1=$(undora prompt "$status" "$time" "${COLUMNS:-80}") || PS1='\u@\h:\w\$ '
        __undora_started=
    }
    PROMPT_COMMAND=__undora_prompt
    trap '[ "$BASH_COMMAND" = __undora_prompt ] || __undora_before' DEBUG
    alias ls='ls --color=auto' ll='ls -lh --color=auto' grep='grep --color=auto'
fi
