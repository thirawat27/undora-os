# The commands in a terminal speak English on a Thai system: Thai does not fit the cells of a
# terminal well. Files and names in Thai are shown as before, and so are the programs of the
# desktop. To have Thai here too: touch ~/.config/undora-thai-terminal
if [ -z "$LANGUAGE$LC_ALL$LC_MESSAGES" ] && [ ! -e "$HOME/.config/undora-thai-terminal" ]; then
    # Only for a person who types: greetd starts the desktop by this file too, in a shell that has a PS1.
    case $-:$LANG in
    *i*:th_*) export LANGUAGE=en LC_MESSAGES=en_US.UTF-8 LC_TIME=en_US.UTF-8 ;;
    esac
fi
