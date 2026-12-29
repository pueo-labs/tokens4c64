.setcpu "6502"
.code
.word $0801
.word end_basic
.word 10
.byte $9e, "2061", 0
end_basic: .word 0

screen    = $0400
color_ram = $d800
lamp_off  = 40*2 + 35
dial_off  = 40*4 + 4
rain1_off = 40*4 + 28
rain2_off = 40*5 + 28
draft     = screen + 40*7 + 4
preview   = screen + 40*12 + 4
on_air    = screen + 40*17 + 4
width     = 32
getin     = $ffe4

; Upper-case PETSCII labels to VIC screen codes.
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

start:
    cld
    lda #0
    sta $d020
    sta $d021
    sta length
    sta ready
    sta frame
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

    label_row 2, "L A T E   L I N E   /   6 4"
    label_row 3, "================================"
    label_row 6, "01  YOUR LETTER"
    label_row 11, "02  PREVIEW"
    label_row 16, "03  ON AIR"
    label_row 21, "RETURN PREVIEW    F1 AIR"
    label_row 22, "DEL EDIT          F3 CLEAR DRAFT"

    ; Static radio face background: tuning lamp, 8-column dial scale, 8x2 rain window.
    lda #42                     ; '*' lamp glyph
    sta screen + lamp_off
    ldx #7
init_face:
    lda #45                     ; '-' dial track
    sta screen + dial_off,x
    lda #11                     ; dark grey track
    sta color_ram + dial_off,x
    lda #32                     ; ' ' empty rain window
    sta screen + rain1_off,x
    sta screen + rain2_off,x
    lda #6                      ; dark blue window
    sta color_ram + rain1_off,x
    sta color_ram + rain2_off,x
    dex
    bpl init_face

    ldx #width-1
colors:
    lda #1
    sta color_ram + (draft-screen),x
    lda #7
    sta color_ram + (preview-screen),x
    lda #5
    sta color_ram + (on_air-screen),x
    dex
    bpl colors

    jsr draw_frame

poll:
    jsr getin
    cmp #0
    bne handle_key
    jsr step_face
    jmp poll

handle_key:
    cmp #$86
    beq cancel
    cmp #$85
    beq commit
    cmp #13
    beq prepare
    cmp #20
    beq erase
    cmp #32
    bcc poll_step
    cmp #91
    bcs poll_step
    ldx length
    cpx #width
    bcs poll_step
    and #$3f
    sta draft,x
    inc length
    jmp invalidate
erase:
    ldx length
    beq poll_step
    dex
    stx length
    lda #32
    sta draft,x
    jmp invalidate
prepare:
    ldx length
    beq poll_step
    stx ready
    ldx #width-1
copy:
    lda draft,x
    sta preview,x
    dex
    bpl copy
    jmp poll_step
commit:
    ldx ready
    beq poll_step
    ldx #width-1
broadcast:
    lda preview,x
    sta on_air,x
    dex
    bpl broadcast
cancel:
    lda #0
    sta length
    lda #32
    ldx #width-1
reset:
    sta draft,x
    dex
    bpl reset
invalidate:
    lda #0
    sta ready
    lda #32
    ldx #width-1
discard:
    sta preview,x
    dex
    bpl discard
poll_step:
    jsr step_face
    jmp poll

; Erase only the 3 previous moving cells, advance frame (0..7), draw the 4 new cells.
step_face:
    ldy frame
    ldx dial_pos,y
    lda #45                     ; '-'
    sta screen + dial_off,x
    lda #11
    sta color_ram + dial_off,x
    ldx rain1_pos,y
    lda #32
    sta screen + rain1_off,x
    lda #6
    sta color_ram + rain1_off,x
    ldx rain2_pos,y
    lda #32
    sta screen + rain2_off,x
    lda #6
    sta color_ram + rain2_off,x
    iny
    tya
    and #7
    sta frame
draw_frame:
    ldy frame
    lda lamp_colors,y
    sta color_ram + lamp_off
    ldx dial_pos,y
    lda #42                     ; '*'
    sta screen + dial_off,x
    lda #7                      ; yellow needle
    sta color_ram + dial_off,x
    ldx rain1_pos,y
    lda #47                     ; '/'
    sta screen + rain1_off,x
    lda #14                     ; light blue rain
    sta color_ram + rain1_off,x
    ldx rain2_pos,y
    lda #47                     ; '/'
    sta screen + rain2_off,x
    lda #14
    sta color_ram + rain2_off,x
    rts

; Compact 32-byte animation table (8 frames x 4 tables).
lamp_colors: .byte 8, 7, 1, 7, 8, 10, 8, 7
dial_pos:    .byte 0, 1, 2, 3, 4, 3, 2, 1
rain1_pos:   .byte 7, 6, 5, 4, 3, 2, 1, 0
rain2_pos:   .byte 6, 5, 4, 3, 2, 1, 0, 7

length: .byte 0
ready:  .byte 0
frame:  .byte 0
