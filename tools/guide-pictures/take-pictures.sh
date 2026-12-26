#!/usr/bin/env bash
# Takes the manual's pictures from the real editor, into docs/manual/pictures.
#
#   cargo build -p app
#   tools/guide-pictures/take-pictures.sh          # every picture
#   BIN=<installed program> tools/guide-pictures/take-pictures.sh newer
#                                                  # its Export page as people
#                                                  # see it, with real sizes
#   tools/guide-pictures/take-pictures.sh town     # one part: first-level,
#                                                  # platformer, town, newer, yard or tour
#
# Needs Xvfb, xdotool, xclip, ImageMagick and a Vulkan driver (Mesa's
# software one will do). It draws on a screen of its own, 1440 x 900, with a
# new folder as its home, so it never touches real settings or projects.
#
# The steps press keys and click at places on that screen, so a change to the
# interface may move what they click: look at every picture before keeping it.
# "first-level" makes the first chapter's level by the chapter's own steps.
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
BIN="${BIN:-$ROOT/target/debug/cascade-engine}"
OUT="${OUT:-$ROOT/docs/manual/pictures}"
WORK="$(mktemp -d /tmp/guide-pictures-XXXXXX)"
SCREEN=":${SCREEN_NUMBER:-78}"
LEVEL="$ROOT/samples/first-level"
[ -x "$BIN" ] || { echo "No program at $BIN: build it first (cargo build -p app)."; exit 1; }
unset WAYLAND_DISPLAY
export DISPLAY="$SCREEN" WGPU_BACKEND=vulkan
Xvfb "$SCREEN" -screen 0 1440x900x24 >/dev/null 2>&1 &
XVFB=$!
sleep 2
EDITOR_GROUP=""
stop_editor() {
    [ -n "$EDITOR_GROUP" ] && kill -- "-$EDITOR_GROUP" 2>/dev/null
    EDITOR_GROUP=""
}
trap 'stop_editor; kill $XVFB 2>/dev/null' EXIT

# The editor started in a new home folder, on a project or on the launcher.
start() {
    stop_editor
    HOME="$EDHOME" XDG_CONFIG_HOME="$EDHOME/.config" XDG_DATA_HOME="$EDHOME/.local/share" \
        setsid sh -c 'echo $$ >"$0"; exec "$@"' "$WORK/group" "$BIN" "$@" >"$WORK/log" 2>&1 </dev/null &
    sleep 1
    EDITOR_GROUP="$(cat "$WORK/group")"
    for _ in $(seq 60); do
        xdotool search --name Cascade >/dev/null 2>&1 && break
        sleep 0.5
    done
    sleep 4
    local window
    window="$(xdotool search --name Cascade | head -1)"
    xdotool windowmove "$window" 0 0 windowsize "$window" 1440 900 2>/dev/null
    sleep 1
}
open_sample() {
    EDHOME="$(mktemp -d "$WORK/home-XXXX")"
    mkdir -p "$EDHOME/Games"
    cp -r "$ROOT/samples/$1" "$EDHOME/Games/"
    [ "$1" = town ] && cp "$ROOT"/tools/guide-pictures/files/* "$EDHOME/Games/town/"
    start "$EDHOME/Games/$1"
    f
}

# Steps. f: the keys to the window. k: press keys. t: type. c, r, d: click,
# right-click, double-click. g: drag. m: move the pointer.
f() {
    local window
    window="$(xdotool search --onlyvisible --name "" 2>/dev/null | while read -r w; do
        [ -n "$(xdotool getwindowname "$w")" ] && echo "$w"
    done | tail -1)"
    xdotool windowfocus --sync "$window"
}
k() { f; xdotool key "$@"; sleep 0.6; }
t() { f; xdotool type --delay 40 -- "$*"; sleep 0.5; }
c() { xdotool mousemove "$1" "$2"; sleep 0.25; xdotool click 1; sleep 0.7; }
r() { xdotool mousemove "$1" "$2"; sleep 0.25; xdotool click 3; sleep 0.7; }
d() { xdotool mousemove "$1" "$2"; sleep 0.25; xdotool click --repeat 2 --delay 110 1; sleep 0.8; }
m() { xdotool mousemove "$1" "$2"; sleep 0.5; }
g() {
    xdotool mousemove "$1" "$2" mousedown 1
    sleep 0.25
    for i in $(seq 10); do
        xdotool mousemove $(($1 + ($3 - $1) * i / 10)) $(($2 + ($4 - $2) * i / 10))
        sleep 0.06
    done
    sleep 0.25
    xdotool mouseup 1
    sleep 0.7
}
# A place in the level on the screen, at 100%; a rectangle of cells dragged;
# a number typed in a box.
W2() { python3 -c "print(round(685+32*($1)),round(353-32*($2)))"; }
box() { g $(W2 "$1" "$2") $(W2 "$3" "$4"); }
num() { d "$1" "$2"; f; xdotool key ctrl+a; xdotool type -- "$3"; xdotool key Return; sleep 0.4; }
# Properties scrolled up or down.
up() { for _ in 1 2 3; do xdotool mousemove 1280 "${1:-700}" click --repeat 12 4; done; sleep 0.6; }
down() { xdotool mousemove 1280 "${2:-700}" click --repeat "${1:-10}" 5; sleep 0.6; }
find_() { k Escape; k space; t "$1"; sleep 0.4; k Return; sleep 0.9; }
zoom_() { c 298 93; c 300 "$1"; sleep 0.5; }
picture() { c 1330 397; sleep 0.3; t "$1"; k Return; sleep 0.4; }
paste() {
    printf '%s' "$1" | xclip -selection clipboard -loops 0 >/dev/null 2>&1 &
    sleep 0.3
    f
    xdotool key ctrl+v
    sleep 0.6
}
# The code page filled with a file of the finished level, and saved.
code() { c 700 400; k ctrl+a; paste "$(cat "$1")"; k ctrl+s; sleep 3; }
# The first chapter's first example: the hero before it has hearts.
first_code() { awk '/^```cas$/{on=1;next} /^```$/{if(on)exit} on' "$ROOT/docs/manual/first-level.md" >"$WORK/first.cas"; }
starter_pictures() {
    mkdir -p "$P/art"
    for name in tiles hero slime coin door; do
        cp "$ROOT/docs/manual/pictures/save-$name.png" "$P/art/$name.png"
    done
}
# File › Project settings, open on its tab.
settings() { c 36 22; c 75 480; sleep 1; }
# A picture: the screen from x y, w by h, made `width` across if given.
shot() {
    sleep 0.8
    import -window root "$WORK/look.png"
    convert "$WORK/look.png" -crop "${4}x${5}+${2}+${3}" +repage ${6:+-resize ${6}x} -strip -dither None -colors 192 "PNG8:$OUT/$1.png"
    echo "  $1.png"
}
# The last picture's screen again, with numbered marks: x y number, and so on.
label_() {
    local name=$1 marks=()
    shift
    while [ $# -gt 0 ]; do
        marks+=(-fill '#5c9cff' -stroke '#0e0e0e' -strokewidth 2 -draw "circle $1,$2 $(($1 + 14)),$2"
            -fill '#0e0e0e' -stroke none -font "$ROOT/crates/app/assets/fonts/Inter-SemiBold.ttf" -pointsize 17
            -draw "text $(($1 - 5 * ${#3})),$(($2 + 6)) '$3'")
        shift 3
    done
    convert "$WORK/look.png" "${marks[@]}" -resize 1100x -strip -dither None -colors 192 "PNG8:$OUT/$name.png"
}

part_first_level() {
    # A short home, since New project shows where it is.
    EDHOME=/tmp/games
    mkdir "$EDHOME" 2>/dev/null || EDHOME="$(mktemp -d /tmp/games-XXXX)"
    P="$EDHOME/Cascade Engine projects/Hollow"
    first_code
    start
    f
    shot launcher 0 0 1440 600 1000
    c 1362 48; t "Hollow"; shot new-project 440 310 560 280; c 897 537; sleep 6
    starter_pictures; sleep 3
    c 36 22; shot file-menu 0 0 460 540; k Escape
    c 330 700; sleep .6; shot first-pictures 250 632 870 170
    r 763 720; c 834 594; sleep 2; shot first-sheet 0 0 1440 900 1100; k ctrl+s
    c 36 22; c 85 294; t Ground; k Return; sleep 1.5; c 211 59; c 260 89; sleep .6; k ctrl+s
    c 295 59; c 330 675; sleep .5; g 547 720 685 350; sleep 1
    num 1290 200 0; num 1390 200 0
    k u; c 344 748; box -12.5 -2.5 12.5 -7.5; c 288 748; box -12.5 -1.5 12.5 -1.5
    shot first-painting 0 0 1440 900 1100
    c 456 748; box 2.5 .5 5.5 .5; box 7.5 2.5 11.5 2.5; c 400 748; box -12.5 -.5 -12.5 5.5; box 12.5 -.5 12.5 5.5; k Escape
    c 1300 97; sleep .4; shot component-menu 1120 44 320 400; c 1160 153; sleep .5; k ctrl+s
    c 270 22; sleep .4; shot create-entity-menu 190 0 420 260; c 319 87; sleep .5; shot new-entity 405 195 630 510; t Player; k Return; sleep 1.5
    num 1290 301 -10; num 1390 301 -1; k ctrl+s
    num 1290 327 -10; num 1390 327 -1; k ctrl+s
    c 1188 180; sleep 1; c 60 85; sleep .4; up; picture hero; k ctrl+s; shot first-player 0 0 1440 900 1100
    c 1396 97; sleep .4; shot code-menu 1000 44 440 200; c 1360 153; sleep .5; t Hero; k Return; sleep 1.5
    code "$WORK/first.cas"; shot first-code 250 44 870 590
    c 398 59; k ctrl+s; c 295 59; k ctrl+s
    c 1174 22; sleep 2; f; xdotool keydown d; sleep .5; xdotool keyup d keydown a; sleep .35; xdotool keyup a; sleep .3; shot first-playing 0 0 1440 900 1100; c 1174 22; sleep 1.5
    c 295 59; k Escape; c 270 22; c 319 135; t Slime; k Return; sleep 1.5; num 1290 327 0; num 1390 327 -1; k ctrl+s
    c 1188 180; sleep 1; c 60 85; up; picture slime; c 1300 97; c 1160 177; sleep .5; down 10
    num 1282 192 1.2; num 1382 192 1.2; shot slime-zone 1120 74 320 270; up
    c 1396 97; sleep .5; c 1360 231; sleep .5; t Hurts; k Return; sleep 1.5; code "$LEVEL/Hurts.cas"; shot code-mistakes 250 44 870 590
    c 500 59; k ctrl+s; c 330 675; sleep .5; d 619 720; sleep 1.5; code "$LEVEL/Hero.cas"
    c 295 59; k ctrl+s
    c 295 59; c 270 22; c 319 159; t Coin; k Return; sleep 1.5; num 1290 327 -5; num 1390 327 -1; k ctrl+s
    c 1188 180; sleep 1; c 60 85; up; picture coin; k ctrl+s; c 295 59; sleep 1
    c 330 675; g 547 720 $(W2 4 1); sleep .6; num 1290 327 4; num 1390 327 1; g 547 720 $(W2 9 3); sleep .6; num 1290 327 9; num 1390 327 3; k ctrl+s
    c 410 59; c 85 109; sleep .5
    c 1145 652; k ctrl+s; c 295 59; k Escape; c 270 22; c 319 54; sleep .4; t Room; k Return; sleep .4; num 1290 200 0; num 1390 200 0; c 1300 97; c 1160 461; sleep .5
    num 1290 370 26; num 1390 370 14; num 1390 398 -1; k ctrl+s; shot first-room 0 0 1440 900 1100
    c 36 22; c 85 150; sleep .5; t Hud; k Return; sleep 1.5; c 1146 187; c 290 122; sleep .4; c 1324 304; k ctrl+a; t 'Coins {CoinCount.total}'; k Return; sleep .4; k ctrl+s; shot first-screen 250 44 1190 590 1000
    c 295 59; k Escape; c 1170 144; sleep .3; c 1165 173; sleep .5; k ctrl+s
    c 36 22; c 85 54; sleep .5; t Cave; k Return; sleep 1.5; c 330 675; sleep .5; g 691 720 685 300; sleep 1; num 1290 200 0; num 1390 200 0
    k u; c 400 748; box -9.5 -1.5 9.5 -5.5; box -9.5 -.5 -9.5 4.5; box 9.5 -.5 9.5 4.5; k Escape; c 1300 97; c 1160 153; sleep .5; k ctrl+s; k Escape; sleep .5
    c 330 675; sleep .5
    g 475 828 $(W2 -7 -1); sleep .8; num 1290 327 -7; num 1390 327 -1; g 619 720 $(W2 2 -1); sleep .6; num 1290 327 2; num 1390 327 -1; k ctrl+s; shot first-cave 0 0 1440 900 1100
    c 295 59; c 330 699; sleep .5; g 547 720 $(W2 11 3); sleep .8; num 1290 200 11; num 1390 200 3; c 1300 97; c 1160 177; sleep .5; up; c 1396 97; sleep .4; c 1360 279; sleep .5; t Door; k Return; sleep 1.5; code "$LEVEL/Door.cas"; shot first-door-code 250 44 870 590; c 295 59; sleep .5; down 12
    c 1325 722; sleep .4; shot door-leads-to 1120 640 320 230; c 1262 752; sleep .5
    k ctrl+s; k Escape
}

part_platformer() {
    open_sample platformer
    shot level-list 0 44 250 590
    k space; t "sl"; shot search 480 0 640 420; k Escape
    find_ "Hero"; zoom_ 193; shot character-jump 250 74 1190 560 1000; down 9; shot character-card 1120 74 320 560; up
    find_ "Lift path"; zoom_ 169; shot path 250 74 1190 560 1000
    find_ "Room 1"; zoom_ 169; shot camera-area 250 74 1190 560 1000
    find_ "Spikes"; zoom_ 193; shot zone 250 74 1190 560 1000
    find_ "hero.canim"; c 262 187; sleep .5; c 476 99; sleep .4; shot clips 250 44 870 590
    c 295 59; settings; shot project-settings 0 0 1440 640 1100
    c 75 476; sleep .6; shot input-page 0 44 1120 590 1000
    c 295 59; k Escape; c 1174 22; sleep 2.5; f; xdotool keydown d; sleep .9; xdotool keyup d; sleep .3; c 88 181; sleep .5; k shift+Escape; sleep .5; c 88 181; sleep .5; shot playing 0 0 1440 900 1100; down 40; sleep .5; shot live-card 1120 330 320 546; up; c 75 541; sleep .4; num 1290 200 34; c 75 565; sleep .4; num 1290 200 38; sleep .5; c 380 649; sleep .5; shot console 250 632 870 245; c 1174 22; sleep 2; shot changes 250 632 870 245
}

part_town() {
    open_sample town
    find_ "Mira.cconv"; sleep 1; c 610 247; sleep .5; shot conversation 0 44 1440 590 1100
    c 295 59; k Escape; settings; c 75 571; sleep .6; shot languages 0 44 1120 590 1000; c 480 545
    c 295 59; k Escape; c 36 22; c 85 222; sleep .4; t Sparks; k Return; sleep 2; shot effect 0 0 1440 640 1100; k ctrl+s
    c 295 59; r 700 830; shot library-menu 690 420 270 420; k Escape
    find_ "Crops.ctable"; sleep 1; c 400 160; shot table 250 44 1190 590 1000
    c 295 59; find_ "Walker.cskeleton"; sleep 1; c 290 184; sleep .4; c 400 520; sleep .4; c 355 575; sleep .4; shot skeleton 250 44 870 590
}

part_newer() {
    open_sample platformer
    find_ "SlimeCut.cmoment"; sleep 1; shot moment 0 44 1440 590 1100
    c 295 59; find_ "Hero"; down 18; shot trail 1120 74 320 400; up
    c 36 22; c 85 246; sleep .4; t Jump; k Return; sleep 1.5; shot sound 250 44 1190 590 1000
    c 295 59; k Escape; c 36 22; c 75 504; sleep 3; shot export 0 44 1440 590 1100
    c 295 59; find_ "hero.cas"; sleep .5; c 262 367; c 1174 22; sleep 2.5; shot stops 250 44 1190 590 1000
    open_sample flow-level
    find_ "Hero.cflow"; sleep 1.5; for _ in 1 2 3; do xdotool mousemove 270 330 click 4; sleep .15; done; sleep .5; shot flow 0 44 1440 590 1100
}

part_yard() {
    open_sample yard
    find_ "Crate5"; zoom_ 169; shot crates 250 74 870 560; down 9; shot body-card 1120 74 320 560; up
    find_ "Seesaw"; zoom_ 169; down 20; shot joint-card 1120 74 320 560; up
    find_ "Fan"; zoom_ 169; shot wind 250 74 870 560
    find_ "Glass2"; down 24; shot breaks-card 1120 74 320 560; up
    c 1174 22; sleep 3; f; xdotool keydown d; sleep .8; xdotool keyup d; sleep 1; shot yard-playing 0 0 1440 900 1100
}

part_tour() {
    open_sample first-level
    shot tour 0 0 1440 900 1100; label_ tour 60 22 1 250 22 2 560 22 3 960 22 4 1240 22 5 150 59 6 470 59 7 660 93 8 520 601 9 1290 100 10 700 649 11 640 888 12
    c 60 277; sleep .5; c 1260 59; sleep .5; shot links 1120 44 320 420; c 1174 59
    sed -i 's/entity.position.x</entity.positon.x</; s/entity.mirrored/entity.mirored/' "$EDHOME/Games/first-level/Hero.cas"; sleep 4; c 480 649; sleep 1; shot problems 250 632 870 245
}

for part in ${1:-first-level platformer town newer yard tour}; do
    echo "$part"
    "part_${part//-/_}"
done
echo "Look at every picture in $OUT before keeping it."
