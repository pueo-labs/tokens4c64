.setcpu "6502"
.code

; Standalone stock 6510 packed ternary lookup tile bench.
; Four ternary weights in {-1, 0, +1} pack into one base-3 byte (0..80)
; with trit mapping 0 -> 0, 1 -> +1, 2 -> -1 in group-major order.
; Uses $FB-$FC (free user zero page) and 4 stack bytes.
; A, X, Y and flags clobbered. Carry set on invalid size or weight byte.
wptr        = $fb               ; two free user zero-page bytes
act         = $2200             ; up to 192 signed activation bytes (4 * groups)
rows        = $2300             ; output rows (0..64)
groups      = $2301             ; 4-weight activation groups (0..48)
val_lo      = $2302             ; sign-extended activation scratch
val_hi      = $2303
stride      = $2304
stage       = $2305
act_idx     = $2306
group_left  = $2307
rows_m1     = $2308
lut_lo      = $2400             ; 81-entry signed 16-bit group LUT (low bytes)
lut_hi      = $2500             ; 81-entry signed 16-bit group LUT (high bytes)
acc_lo      = $2600             ; up to 64 signed 16-bit outputs (low bytes)
acc_hi      = $2640             ; up to 64 signed 16-bit outputs (high bytes)
weights     = $3000             ; up to 3,072 group-major packed weight bytes

ternary:
    cld
    lda groups
    cmp #49
    bcs invalid_args
    lda rows
    cmp #65
    bcs invalid_args
    tax
    bne init_acc
    clc
    rts

invalid_args:
    ldx #63
clear_fail:
    jsr zero_acc
    sec
    rts

zero_acc:
    lda #0
zero_rows:
    sta acc_lo,x
    sta acc_hi,x
    dex
    bpl zero_rows
    rts

init_acc:
    dex
    stx rows_m1
    jsr zero_acc

    lda groups
    bne init_loop
    clc
    rts

init_loop:
    sta group_left
    lda #0
    sta act_idx
    sta lut_lo
    sta lut_hi
    lda #<weights
    sta wptr
    lda #>weights
    sta wptr+1

group_loop:
    lda #0
    sta stage
build_lut:
    ldx act_idx
    lda act,x
    inc act_idx
    sta val_lo
    asl a
    lda #0
    sbc #0
    eor #$ff
    sta val_hi
    ldx stage
    lda strides,x
    jsr expand_lut
    inc stage
    lda stage
    cmp #4
    bne build_lut

    ldy rows_m1
accum_row:
    lda (wptr),y
    cmp #81
    bcs fail_weights
    tax
    clc
    lda acc_lo,y
    adc lut_lo,x
    sta acc_lo,y
    lda acc_hi,y
    adc lut_hi,x
    sta acc_hi,y
    dey
    bpl accum_row

    clc
    lda wptr
    adc rows
    sta wptr
    bcc next_group
    inc wptr+1
next_group:
    dec group_left
    bne group_loop
    clc
    rts

fail_weights:
    ldx rows_m1
    jmp clear_fail

; Expand lut[0..S-1] to lut[S..2S-1] (+val) and lut[2S..3S-1] (-val).
; Entry: A = stride S (1, 3, 9, or 27), (val_lo, val_hi) = signed activation.
expand_lut:
    sta stride
    asl a
    tay
    dey
    ldx stride
    dex
plus_loop:
    clc
    lda lut_lo,x
    adc val_lo
    sta lut_lo,y
    lda lut_hi,x
    adc val_hi
    sta lut_hi,y
    dey
    dex
    bpl plus_loop

    lda stride
    asl a
    clc
    adc stride
    tay
    dey
    ldx stride
    dex
minus_loop:
    sec
    lda lut_lo,x
    sbc val_lo
    sta lut_lo,y
    lda lut_hi,x
    sbc val_hi
    sta lut_hi,y
    dey
    dex
    bpl minus_loop
    rts

strides:
    .byte 1, 3, 9, 27
