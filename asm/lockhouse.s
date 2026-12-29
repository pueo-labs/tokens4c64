.setcpu "6502"
.code
.word $0801
.word end_basic
.word 10
.byte $9e, "2061", 0
end_basic: .word 0

screen     = $0400
charset    = $2200          ; 16 custom 8x8 tiles (screen codes 64..79) in $2000 VIC bank
vic_mem    = $d018
vic_border = $d020
vic_bg     = $d021
sid_freq_l = $d400
sid_freq_h = $d401
sid_ctrl   = $d404
sid_ad     = $d405
sid_sr     = $d406
sid_vol    = $d418
color_ram  = $d800
joy2       = $dc00
getin      = $ffe4

view_row0  = screen + 40*4 + 12
col_row0   = color_ram + 40*4 + 12
banner_row = screen + 40*13 + 4
marks_row  = screen + 40*15 + 4
status_row = screen + 40*17 + 4
hud_width  = 32

.macro label_row row, message
    .local string, draw, next
    jmp draw
string:
    .repeat .strlen(message), i
        .byte .strat(message, i) & $3f
    .endrepeat
draw:
    ldx #.strlen(message)-1
next:
    lda string,x
    sta screen + 40*row + 4,x
    dex
    bpl next
.endmacro

.macro blit_row r
    .local loop, from23, store
    ldx #0
loop:
    ldy view_off
    lda view
    cmp #2
    bcs from23
    lda views_01,y
    jmp store
from23:
    lda views_23,y
store:
    sta view_row0 + 40*r,x
    sec
    sbc #64
    tay
    lda tile_color,y
    sta col_row0 + 40*r,x
    inc view_off
    inx
    cpx #16
    bne loop
.endmacro

start:
    cld
    lda #0
    sta vic_border
    sta vic_bg
    sta view
    sta clues
    sta solved
    sta left_scene
    sta status_id
    sta motif_step
    sta prev_joy

    ; Configure VIC-II: screen at $0400, custom character bank at $2000.
    lda #$18
    sta vic_mem

    ; Copy 16 original 8x8 custom tiles (128 bytes) into $2200..$227F.
    ldx #127
copy_tiles:
    lda tile_bitmaps,x
    sta charset,x
    dex
    bpl copy_tiles

    ; Initialize SID voice 1 volume and neutral envelope.
    lda #$0f
    sta sid_vol
    lda #$09
    sta sid_ad
    lda #$00
    sta sid_sr

    ; Clear screen and set default light-cyan text color.
    ldx #0
clear:
    lda #32
    .repeat 4, i
        sta screen + 248*i,x
    .endrepeat
    lda #3
    .repeat 4, i
        sta color_ram + 248*i,x
    .endrepeat
    inx
    bne clear

    label_row 1, "L O W   W A T E R   /   C 6 4"
    label_row 2, "================================"
    label_row 21, "A/D OR JOY TURN    SPACE INSPECT"
    label_row 22, "1-3 GATE  Q LEAVE  R REOPEN"

    ldx #hud_width-1
hud_colors:
    lda #1
    sta color_ram + (banner_row - screen),x
    lda #7
    sta color_ram + (marks_row - screen),x
    lda #5
    sta color_ram + (status_row - screen),x
    dex
    bpl hud_colors

    jsr redraw_all

poll:
    jsr getin
    cmp #0
    bne handle_key

    ; Poll C64 joystick port 2 ($DC00, active-low bits 2=left, 3=right, 4=fire).
    lda joy2
    eor #$ff
    and #$1c
    sta cur_joy
    eor prev_joy
    and cur_joy
    sta joy_edge
    lda cur_joy
    sta prev_joy
    lda joy_edge
    beq poll
    and #$04
    bne do_turn_left
    lda joy_edge
    and #$08
    beq check_joy_fire
    jmp do_turn_right
check_joy_fire:
    lda joy_edge
    and #$10
    beq joy_done
    jmp do_inspect
joy_done:
    jmp poll

handle_key:
    cmp #82                     ; 'R' reopen
    beq do_reopen
    ldx left_scene
    bne poll                    ; ignore scene controls while left
    cmp #81                     ; 'Q' leave
    beq do_leave
    cmp #65                     ; 'A' turn left
    beq do_turn_left
    cmp #68                     ; 'D' turn right
    beq do_turn_right
    cmp #32                     ; SPACE inspect/act
    bne not_space
    jmp do_inspect
not_space:
    cmp #13                     ; RETURN inspect/act
    bne not_return
    jmp do_inspect
not_return:
    cmp #49                     ; '1' gate 1
    bne not_gate1
    jmp do_gate_wrong
not_gate1:
    cmp #50                     ; '2' gate 2 (correct once aligned)
    bne not_gate2
    jmp do_gate_2
not_gate2:
    cmp #51                     ; '3' gate 3
    bne not_gate3
    jmp do_gate_wrong
not_gate3:
    jmp poll

do_reopen:
    lda left_scene
    beq poll
    lda #0
    sta left_scene
    lda #10                     ; STATUS_REOPENED
    sta status_id
    jsr redraw_all
    jmp poll

do_leave:
    lda #1
    sta left_scene
    lda #9                      ; STATUS_LEFT
    sta status_id
    jsr redraw_status_only
    jmp poll

do_turn_left:
    lda left_scene
    bne poll_jump
    lda view
    sec
    sbc #1
    and #3
    sta view
    lda #0                      ; STATUS_READY
    sta status_id
    jsr play_turn_motif
    jsr redraw_all
    jmp poll

do_turn_right:
    lda left_scene
    bne poll_jump
    lda view
    clc
    adc #1
    and #3
    sta view
    lda #0                      ; STATUS_READY
    sta status_id
    jsr play_turn_motif
    jsr redraw_all
    jmp poll

poll_jump:
    jmp poll

do_inspect:
    lda left_scene
    bne poll_jump
    lda view
    cmp #1
    beq inspect_east
    cmp #3
    beq inspect_west
    cmp #2
    beq inspect_south
    ; View 0 (North wall): no flood mark here.
    lda #5                      ; STATUS_NORTH_EMPTY
    sta status_id
    jsr redraw_hud
    jmp poll

inspect_east:
    lda clues
    and #1
    bne east_already
    lda clues
    ora #1
    sta clues
    lda #1                      ; STATUS_LOGGED_EAST
    sta status_id
    jsr redraw_hud
    jmp poll
east_already:
    lda #3                      ; STATUS_EAST_DUP
    sta status_id
    jsr redraw_hud
    jmp poll

inspect_west:
    lda clues
    and #2
    bne west_already
    lda clues
    ora #2
    sta clues
    lda #2                      ; STATUS_LOGGED_WEST
    sta status_id
    jsr redraw_hud
    jmp poll
west_already:
    lda #4                      ; STATUS_WEST_DUP
    sta status_id
    jsr redraw_hud
    jmp poll

inspect_south:
    lda clues
    cmp #3
    beq south_ready
    lda #6                      ; STATUS_NEED_BOTH
    sta status_id
    jsr redraw_hud
    jmp poll
south_ready:
    jmp solve_gate_2

do_gate_wrong:
    lda view
    cmp #2
    beq gate_wrong_v2
    jmp poll
gate_wrong_v2:
    lda clues
    cmp #3
    bne need_both_gate
    lda #7                      ; STATUS_WRONG_GATE
    sta status_id
    jsr redraw_hud
    jmp poll

do_gate_2:
    lda view
    cmp #2
    beq gate2_v2
    jmp poll
gate2_v2:
    lda clues
    cmp #3
    bne need_both_gate
solve_gate_2:
    lda #1
    sta solved
    lda #8                      ; STATUS_SOLVED
    sta status_id
    jsr redraw_hud
    jmp poll

need_both_gate:
    lda #6                      ; STATUS_NEED_BOTH
    sta status_id
    jsr redraw_hud
    jmp poll

; Neutral 3-note cycling SID voice-1 turn motif (signals turn, never answer).
play_turn_motif:
    ldx motif_step
    lda motif_lo,x
    sta sid_freq_l
    lda motif_hi,x
    sta sid_freq_h
    lda #$10                    ; triangle gate off
    sta sid_ctrl
    lda #$11                    ; triangle gate on
    sta sid_ctrl
    inx
    cpx #3
    bcc motif_store
    ldx #0
motif_store:
    stx motif_step
    rts

redraw_all:
    jsr draw_view
redraw_hud:
    jsr draw_banner
    jsr draw_marks
redraw_status_only:
    jsr draw_status
    rts

; Blit 16x8 baked character tiles + per-tile colors from active view (0..3).
draw_view:
    lda view
    and #1
    beq base_zero
    lda #128
    jmp set_off
base_zero:
    lda #0
set_off:
    sta view_off
    blit_row 0
    blit_row 1
    blit_row 2
    blit_row 3
    blit_row 4
    blit_row 5
    blit_row 6
    blit_row 7
    rts

; Copy a 32-byte fixed-width screen-code label from table indexed by A.
draw_banner:
    lda view
    asl a
    asl a
    asl a
    asl a
    asl a                       ; view * 32 (0, 32, 64, 96)
    tay
    ldx #0
banner_loop:
    lda view_labels,y
    sta banner_row,x
    iny
    inx
    cpx #hud_width
    bne banner_loop
    rts

draw_marks:
    lda clues
    asl a
    asl a
    asl a
    asl a
    asl a                       ; clues * 32 (0, 32, 64, 96)
    tay
    ldx #0
marks_loop:
    lda marks_labels,y
    sta marks_row,x
    iny
    inx
    cpx #hud_width
    bne marks_loop
    rts

draw_status:
    lda status_id
    cmp #8
    bcs status_hi
    asl a
    asl a
    asl a
    asl a
    asl a
    tay
    ldx #0
status_lo_loop:
    lda status_labels_lo,y
    sta status_row,x
    iny
    inx
    cpx #hud_width
    bne status_lo_loop
    rts
status_hi:
    sec
    sbc #8
    asl a
    asl a
    asl a
    asl a
    asl a
    tay
    ldx #0
status_hi_loop:
    lda status_labels_hi,y
    sta status_row,x
    iny
    inx
    cpx #hud_width
    bne status_hi_loop
    rts

; 3-note neutral SID Voice 1 turn motif (C4, D4, G3 PAL approx).
motif_lo: .byte $25, $c5, $9b
motif_hi: .byte $11, $13, $0c

; Per-tile VIC-II colors for custom tiles 64..79.
; 64 sky(0), 65 brick(11), 66 roof(12), 67 timber(9), 68 water(6), 69 wet(14),
; 70 high-mark(7), 71 low-mark(3), 72 closed-gate(12), 73 open-arch(5),
; 74 gauge(1), 75 pier(8), 76 lantern(7), 77 sill(15), 78 frame(12), 79 arrow(1)
tile_color:
    .byte 0, 11, 12, 9, 6, 14, 7, 3, 12, 5, 1, 8, 7, 15, 12, 1

; 16 original 8x8 custom VIC-II lockhouse tiles (128 bytes).
tile_bitmaps:
    .byte $00,$00,$00,$00,$00,$00,$00,$00 ; 64 sky
    .byte $ff,$80,$80,$ff,$08,$08,$ff,$80 ; 65 brick
    .byte $18,$3c,$7e,$ff,$ff,$ff,$ff,$ff ; 66 roof
    .byte $ff,$ff,$00,$ff,$ff,$00,$ff,$ff ; 67 timber
    .byte $00,$66,$99,$00,$00,$cc,$33,$00 ; 68 water
    .byte $ff,$aa,$55,$ff,$aa,$55,$ff,$aa ; 69 wet stone
    .byte $00,$ff,$ff,$00,$18,$3c,$18,$00 ; 70 high flood mark
    .byte $00,$00,$3c,$7e,$ff,$7e,$3c,$00 ; 71 low chalk mark
    .byte $ff,$db,$db,$db,$ff,$db,$db,$ff ; 72 closed gate
    .byte $ff,$81,$81,$81,$81,$81,$81,$81 ; 73 open sluice arch
    .byte $18,$7e,$18,$3c,$18,$7e,$18,$18 ; 74 brass gauge
    .byte $3c,$3c,$ff,$3c,$3c,$3c,$ff,$3c ; 75 timber pier
    .byte $18,$3c,$7e,$7e,$3c,$18,$3c,$00 ; 76 lantern
    .byte $ff,$ff,$aa,$aa,$ff,$ff,$00,$00 ; 77 lock sill
    .byte $ff,$c3,$c3,$c3,$c3,$c3,$c3,$ff ; 78 gatehouse frame
    .byte $18,$3c,$7e,$18,$18,$18,$18,$00 ; 79 alignment arrow

; Four baked 16x8 character-tile views (4 x 128 = 512 bytes total).
; View 0 (North wall) and View 1 (East sluice with high flood mark #70).
views_01:
    ; View 0: NORTH WALL (blank north facade, lantern, water below)
    .byte 64,64,66,66,66,66,66,66,66,66,66,66,66,66,64,64
    .byte 64,65,65,65,65,65,65,76,65,65,65,65,65,65,65,64
    .byte 64,65,65,67,67,65,65,65,65,65,65,67,67,65,65,64
    .byte 64,65,65,65,65,65,65,65,65,65,65,65,65,65,65,64
    .byte 64,69,69,69,69,69,69,69,69,69,69,69,69,69,69,64
    .byte 75,77,77,77,77,77,77,77,77,77,77,77,77,77,77,75
    .byte 68,68,68,68,68,68,68,68,68,68,68,68,68,68,68,68
    .byte 68,68,68,68,68,68,68,68,68,68,68,68,68,68,68,68
    ; View 1: EAST SLUICE (high flood mark 70 aligned with gauge 74)
    .byte 64,64,64,66,66,66,66,66,66,66,66,66,66,64,64,64
    .byte 64,64,65,65,65,65,74,65,65,65,65,65,65,65,64,64
    .byte 64,64,65,65,70,70,74,70,70,65,65,65,65,65,64,64
    .byte 64,64,65,65,65,65,74,65,65,65,78,72,78,65,64,64
    .byte 64,69,69,69,69,69,74,69,69,69,78,72,78,69,69,64
    .byte 75,77,77,77,77,77,77,77,77,77,77,77,77,77,77,75
    .byte 68,68,68,68,68,68,68,68,68,68,68,68,68,68,68,68
    .byte 68,68,68,68,68,68,68,68,68,68,68,68,68,68,68,68

; View 2 (South gates 1/2/3) and View 3 (West channel with low chalk mark #71).
views_23:
    ; View 2: SOUTH GATES (three sluice gates: 1 closed, 2 open arch, 3 closed)
    .byte 64,66,66,66,66,66,66,66,66,66,66,66,66,66,66,64
    .byte 64,65,78,78,78,65,78,78,78,65,78,78,78,65,65,64
    .byte 64,65,78,72,78,65,78,73,78,65,78,72,78,65,65,64
    .byte 64,65,78,72,78,65,78,73,78,65,78,72,78,65,65,64
    .byte 64,69,78,72,78,69,78,79,78,69,78,72,78,69,69,64
    .byte 75,77,77,77,77,77,77,77,77,77,77,77,77,77,77,75
    .byte 68,68,68,68,68,68,68,68,68,68,68,68,68,68,68,68
    .byte 68,68,68,68,68,68,68,68,68,68,68,68,68,68,68,68
    ; View 3: WEST CHANNEL (low chalk drawdown mark 71 aligned with arrow 79)
    .byte 64,64,64,66,66,66,66,66,66,66,66,66,66,64,64,64
    .byte 64,64,65,65,65,65,65,65,76,65,65,65,65,65,64,64
    .byte 64,64,65,65,65,67,67,67,67,67,67,65,65,65,64,64
    .byte 64,64,65,65,65,65,71,71,79,71,71,65,65,65,64,64
    .byte 64,69,69,69,69,69,69,69,79,69,69,69,69,69,69,64
    .byte 75,77,77,77,77,77,77,77,77,77,77,77,77,77,77,75
    .byte 68,68,68,68,68,68,68,68,68,68,68,68,68,68,68,68
    .byte 68,68,68,68,68,68,68,68,68,68,68,68,68,68,68,68

.macro sc32 text
    .repeat 32, i
        .if i < .strlen(text)
            .byte .strat(text, i) & $3f
        .else
            .byte 32
        .endif
    .endrepeat
.endmacro

view_labels:
    sc32 "VIEW 0: NORTH WALL"
    sc32 "VIEW 1: EAST SLUICE"
    sc32 "VIEW 2: SOUTH GATES (1 2 3)"
    sc32 "VIEW 3: WEST CHANNEL"

marks_labels:
    sc32 "MARKS: NONE"
    sc32 "MARKS: EAST (SILL 3)"
    sc32 "MARKS: WEST (GATE 2)"
    sc32 "MARKS: EAST+WEST ALIGNED"

status_labels_lo:
    sc32 "TURN A/D OR JOY, SPACE TO CHECK"
    sc32 "LOGGED EAST FLOOD MARK (SILL 3)"
    sc32 "LOGGED WEST CHALK MARK (GATE 2)"
    sc32 "EAST MARK ALREADY LOGGED"
    sc32 "WEST MARK ALREADY LOGGED"
    sc32 "NO FLOOD MARK ON NORTH WALL"
    sc32 "NEED BOTH MARKS BEFORE ACTING"
    sc32 "WRONG GATE - CHECK ALIGNED MARK"

status_labels_hi:
    sc32 "SOLVED: GATE 2 WAS OPENED"
    sc32 "LEFT LOCKHOUSE - PRESS R REOPEN"
    sc32 "REOPENED - SAVED MARKS INTACT"

; Game-owned scene and save state (zero zero-page bytes used).
view:       .byte 0
clues:      .byte 0
solved:     .byte 0
left_scene: .byte 0
status_id:  .byte 0
motif_step: .byte 0
prev_joy:   .byte 0
cur_joy:    .byte 0
joy_edge:   .byte 0
view_off:   .byte 0
