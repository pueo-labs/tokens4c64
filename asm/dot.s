.setcpu "6502"
.code

; Standalone stock 6510 bench. X indexes a pair of signed bytes.
; A, X, Y and flags clobbered. Returns carry set on an invalid count.
left    = $2100
right   = $2200
count   = $2300
sum     = $2301                 ; three little-endian bytes
factor  = $2304                 ; sign-extended left operand, shifted
bits    = $2306
product = $2307                 ; two little-endian bytes

dot:
    cld
    lda #0
    sta sum
    sta sum+1
    sta sum+2
    ldx count
    bne validate
    clc
    rts
validate:
    cpx #193
    bcc pair
    rts                         ; compare set carry and sum is zero

pair:
    dex
    lda right,x
    sta bits
    lda #0
    sta product
    sta product+1
    lda left,x
    sta factor
    asl a                       ; sign into carry
    lda #0
    sbc #0                      ; positive gives $ff, negative gives 0
    eor #$ff
    sta factor+1

    ; Seven positive place values, then subtract the sign bit's weight.
    ldy #7
digit:
    lsr bits
    bcc shift
    clc
    lda product
    adc factor
    sta product
    lda product+1
    adc factor+1
    sta product+1
shift:
    asl factor
    rol factor+1
    dey
    bne digit
    lda bits
    beq accumulate
    sec
    lda product
    sbc factor
    sta product
    lda product+1
    sbc factor+1
    sta product+1

accumulate:
    ; Y is zero after digit. Turn it into the sign extension.
    lda product+1
    bpl add
    dey
add:
    clc
    lda product
    adc sum
    sta sum
    lda product+1
    adc sum+1
    sta sum+1
    tya
    adc sum+2
    sta sum+2
    cpx #0
    bne pair
    clc
    rts
