.setcpu "6502"
.code
.word $0801
.word end_basic
.word 10
.byte $9e, "2061", 0
end_basic: .word 0

screen = $0400
draft = screen + 40*7 + 4
preview = screen + 40*12 + 4
on_air = screen + 40*17 + 4
width = 32
getin = $ffe4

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
    ldx #0
clear:
    lda #32
    .repeat 4, i
        sta screen + 248*i,x
    .endrepeat
    lda #3
    .repeat 4, i
        sta $d800 + 248*i,x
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
    ldx #width-1
colors:
    lda #1
    sta $d800 + (draft-screen),x
    lda #7
    sta $d800 + (preview-screen),x
    lda #5
    sta $d800 + (on_air-screen),x
    dex
    bpl colors

poll:
    jsr getin
    cmp #0
    beq poll
    cmp #$86
    beq cancel
    cmp #$85
    beq commit
    cmp #13
    beq prepare
    cmp #20
    beq erase
    cmp #32
    bcc poll
    cmp #91
    bcs poll
    ldx length
    cpx #width
    bcs poll
    and #$3f
    sta draft,x
    inc length
    jmp invalidate
erase:
    ldx length
    beq poll
    dex
    stx length
    lda #32
    sta draft,x
    jmp invalidate
prepare:
    ldx length
    beq poll
    stx ready
    ldx #width-1
copy:
    lda draft,x
    sta preview,x
    dex
    bpl copy
    jmp poll
commit:
    ldx ready
    beq poll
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
    jmp poll

length: .byte 0
ready: .byte 0
