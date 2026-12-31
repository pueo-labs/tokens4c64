; Night Shift SID: a three-voice autonomous acid-house instrument (#2).
;
; Stock PAL 64 KiB C64 PRG loaded at $0801 (BASIC stub: 10 SYS 2061).
; Zero zero-page bytes are read or written; KERNAL zero page ($0000-$00FF)
; remains untouched. Uses standard uppercase PETSCII charset ($D018 = $14),
; warm-phosphor VIC-II 40x25 HUD ($0400/$D800), 3-voice SID ($D400-$D418) with
; explicit 6581 vs 8580 filter calibration and strict gate-off-before-gate-on
; ordering, Joystick Port 2 ($DC00) + keyboard control, and a bounded 4-slice
; native 6510 integer MAC producer with versioned atomic bar-boundary commits.

.setcpu "6502"
.code
.export ns_magic, cur_bar, session_id, bass_locked, undo_valid
.export sid_cal_8580, sec_voice_mask_tbl, sid_silence_all, restore_undo_buf
.word $0801
.word end_basic
.word 10
.byte $9e, "2061", 0
end_basic: .word 0

screen       = $0400
vic_mem      = $d018
vic_border   = $d020
vic_bg       = $d021
sid_v1_lo    = $d400
sid_v1_hi    = $d401
sid_v1_pw_lo = $d402
sid_v1_pw_hi = $d403
sid_v1_ctrl  = $d404
sid_v1_ad    = $d405
sid_v1_sr    = $d406
sid_v2_lo    = $d407
sid_v2_hi    = $d408
sid_v2_pw_lo = $d409
sid_v2_pw_hi = $d40a
sid_v2_ctrl  = $d40b
sid_v2_ad    = $d40c
sid_v2_sr    = $d40d
sid_v3_lo    = $d40e
sid_v3_hi    = $d40f
sid_v3_ctrl  = $d412
sid_v3_ad    = $d413
sid_v3_sr    = $d414
sid_fc_lo    = $d415
sid_fc_hi    = $d416
sid_res_filt = $d417
sid_mode_vol = $d418
color_ram    = $d800
joy2         = $dc00
getin        = $ffe4

mode_row     = screen + 40*3 + 4
clock_row    = screen + 40*4 + 4
filter_row   = screen + 40*5 + 4
lane1_row    = screen + 40*7 + 4
lane2_row    = screen + 40*8 + 4
lane3_row    = screen + 40*9 + 4
prod_row     = screen + 40*11 + 4
arc_row      = screen + 40*12 + 4

col_mode     = color_ram + 40*3 + 4
col_clock    = color_ram + 40*4 + 4
col_filter   = color_ram + 40*5 + 4
col_lane1    = color_ram + 40*7 + 4
col_lane2    = color_ram + 40*8 + 4
col_lane3    = color_ram + 40*9 + 4
col_prod     = color_ram + 40*11 + 4
col_arc      = color_ram + 40*12 + 4

hud_width    = 32

STYLE_ACID        = 0
STYLE_ELECTRO     = 1
BRIEF_SLOW        = 0
BRIEF_DROP        = 1
SID_6581          = 0
SID_8580          = 1
ENGINE_AUTHORED   = 0
ENGINE_RULES      = 1
ENGINE_NATIVE     = 2

CAND_NONE         = 0
CAND_COMP         = 1
CAND_READY        = 2

PROD_IDLE         = 0
PROD_STEP         = 1
PROD_COMM         = 2
PROD_LATE         = 3
PROD_STAL         = 4
PROD_REJ          = 5
PROD_UNDO         = 6
PROD_KEEP         = 7
PROD_STOP         = 8
PROD_DONE         = 9

OP_HOLD           = 0
OP_FILTER_LIFT    = 1
OP_ACCENT_BITE    = 2
OP_ADD_LEAD_STAB  = 3
OP_SPACE_STRIP    = 4
OP_REBUILD_SURGE  = 5
OP_FILTER_TUCK    = 6
OP_BASS_OCT_MUT   = 7

PERC_REST         = 0
PERC_KICK         = 1
PERC_SNARE        = 2
PERC_HAT          = 3
PERC_OPEN_HAT     = 4

MAX_ATTEMPTS      = 16

.macro sc_str text
    .repeat .strlen(text), i
        .byte .strat(text, i) & $3f
    .endrepeat
.endmacro

.macro label_row row, message
    .local string, draw, next
    jmp draw
string:
    sc_str message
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
    lda #$14
    sta vic_mem
    lda #0
    sta vic_border
    sta vic_bg

    ; Clear screen RAM and set dim phosphor brown default color RAM.
    ldx #0
clear_screen:
    lda #32
    .repeat 4, i
        sta screen + 248*i,x
    .endrepeat
    lda #9
    .repeat 4, i
        sta color_ram + 248*i,x
    .endrepeat
    inx
    bne clear_screen

    ; Warm phosphor hardware synth face static frame and controls legend.
    label_row 1,  "NIGHT SHIFT SID : 3-VOICE SYNTH "
    label_row 2,  "================================"
    label_row 6,  "--------------------------------"
    label_row 10, "--------------------------------"
    label_row 14, "--------------------------------"
    label_row 15, "SPC/A:AUTO X:STOP N:NEW W:TICK  "
    label_row 16, "G:STYLE P:BRIEF F:6581/8580 L:LK"
    label_row 17, "E:ENG T:MOTIF S:SEED U:UND K:KPP"
    label_row 18, "1/2/3:MUTE M:ALL Q:LATE V:BS JOY"

    ldx #hud_width-1
init_colors:
    lda #7
    sta color_ram + 40*1 + 4,x
    sta col_mode,x
    sta col_prod,x
    lda #8
    sta color_ram + 40*2 + 4,x
    sta color_ram + 40*6 + 4,x
    sta color_ram + 40*10 + 4,x
    sta color_ram + 40*14 + 4,x
    sta col_filter,x
    sta col_arc,x
    lda #1
    sta col_clock,x
    dex
    bpl init_colors

    ; Initialize defaults matching NightShiftSid::default().
    lda #0
    sta cur_bar
    sta cur_step
    sta style
    sta brief
    sta sid_model
    sta motif
    sta seed
    sta voice_mutes
    sta auto_active
    sta finished
    sta score_rev
    sta attempts_used
    sta accepted_edits
    sta meaningful_edits
    sta rej_stale
    sta rej_late
    sta rej_lock
    sta undo_valid
    sta kept_count
    sta prod_status
    sta last_commit_op
    sta last_accent_flag
    sta last_active_mask
    sta cand_state
    sta cand_slice
    sta cand_session
    sta cand_rev
    sta cand_target_bar
    sta cand_op
    sta cand_best_lo
    sta cand_best_hi
    sta last_fc_hi
    sta last_res_filt
    sta prev_joy

    lda #ENGINE_NATIVE
    sta engine
    lda #1
    sta bass_locked
    sta session_id

    jsr clear_arr_and_undo
    jsr sid_silence_all
    jsr redraw_all

poll:
    jsr getin
    cmp #0
    bne handle_key

    ; Poll Joystick Port 2 ($DC00, active-low bits: 0=up,1=down,2=left,3=right,4=fire).
    lda joy2
    eor #$ff
    and #$1f
    sta cur_joy
    eor prev_joy
    and cur_joy
    sta joy_edge
    lda cur_joy
    sta prev_joy
    lda joy_edge
    beq poll

    ; Edge-triggered joystick dispatch.
    lda joy_edge
    and #$01
    bne joy_up
    lda joy_edge
    and #$02
    bne joy_down
    lda joy_edge
    and #$04
    bne joy_left
    lda joy_edge
    and #$08
    bne joy_right
    lda joy_edge
    and #$10
    bne joy_fire
    jmp poll

joy_up:
    jmp cmd_style
joy_down:
    jmp cmd_brief
joy_left:
    lda motif
    sec
    sbc #1
    and #3
    sta motif
    jsr redraw_all
    jmp poll
joy_right:
    lda motif
    clc
    adc #1
    and #3
    sta motif
    jsr redraw_all
    jmp poll
joy_fire:
    jmp cmd_master_mute

handle_key:
    cmp #' '
    beq jmp_auto
    cmp #13
    beq jmp_auto
    cmp #'A'
    beq jmp_auto
    cmp #'W'
    beq jmp_tick
    cmp #'X'
    beq jmp_stop
    cmp #'N'
    beq jmp_new
    cmp #'G'
    beq jmp_style
    cmp #'P'
    beq jmp_brief
    cmp #'F'
    beq jmp_sid
    cmp #'L'
    beq jmp_lock
    cmp #'E'
    beq jmp_engine
    cmp #'T'
    beq jmp_motif
    cmp #'S'
    beq jmp_seed
    cmp #'1'
    beq jmp_mute1
    cmp #'2'
    beq jmp_mute2
    cmp #'3'
    beq jmp_mute3
    cmp #'M'
    beq jmp_mute_all
    cmp #'U'
    beq jmp_undo
    cmp #'K'
    beq jmp_keep
    cmp #'Q'
    beq jmp_late
    cmp #'V'
    beq jmp_bass_probe
    jmp poll

jmp_auto:       jmp cmd_auto
jmp_tick:       jmp cmd_tick
jmp_stop:       jmp cmd_stop
jmp_new:        jmp cmd_new
jmp_style:      jmp cmd_style
jmp_brief:      jmp cmd_brief
jmp_sid:        jmp cmd_sid_model
jmp_lock:       jmp cmd_bass_lock
jmp_engine:     jmp cmd_engine
jmp_motif:      jmp cmd_motif
jmp_seed:       jmp cmd_seed
jmp_mute1:      jmp cmd_mute1
jmp_mute2:      jmp cmd_mute2
jmp_mute3:      jmp cmd_mute3
jmp_mute_all:   jmp cmd_master_mute
jmp_undo:       jmp cmd_undo
jmp_keep:       jmp cmd_keep
jmp_late:       jmp cmd_late_probe
jmp_bass_probe: jmp cmd_bass_probe

; --- Command handlers ---

cmd_auto:
    lda finished
    beq auto_enable
    jsr clear_take_state
auto_enable:
    lda #1
    sta auto_active
    jsr redraw_all
    jmp poll

cmd_tick:
    lda auto_active
    beq tick_done
    lda finished
    bne tick_done
    jsr step_tick
    jsr redraw_tick_hud
tick_done:
    jmp poll

cmd_stop:
    lda #0
    sta auto_active
    inc session_id              ; Hook 2 (stop_session_hook)
    lda #PROD_STOP
    sta prod_status
    jsr sid_silence_all         ; Hook 1 (stop_silence_hook)
    jsr redraw_all
    jmp poll

cmd_new:
    jsr clear_take_state
    jsr redraw_all
    jmp poll

cmd_style:
    lda style
    eor #1
    sta style
    jsr redraw_all
    jmp poll

cmd_brief:
    lda brief
    eor #1
    sta brief
    jsr redraw_all
    jmp poll

cmd_sid_model:
    lda sid_model
    eor #1
    sta sid_model
    jsr redraw_all
    jmp poll

cmd_bass_lock:
    lda bass_locked
    eor #1
    sta bass_locked
    jsr redraw_all
    jmp poll

cmd_engine:
    lda engine
    cmp #2
    bcs eng_wrap
    clc
    adc #1
    sta engine
    jmp eng_done
eng_wrap:
    lda #0
    sta engine
eng_done:
    jsr redraw_all
    jmp poll

cmd_motif:
    lda motif
    clc
    adc #1
    and #3
    sta motif
    jsr redraw_all
    jmp poll

cmd_seed:
    lda seed
    clc
    adc #1
    and #7
    sta seed
    jsr redraw_all
    jmp poll

cmd_mute1:
    lda voice_mutes
    eor #1
    sta voice_mutes
    and #1
    beq m1_done
    lda style
    beq m1_acid
    lda #$40
    jmp m1_wr
m1_acid:
    lda #$20
m1_wr:
    sta sid_v1_ctrl
m1_done:
    jsr redraw_all
    jmp poll

cmd_mute2:
    lda voice_mutes
    eor #2
    sta voice_mutes
    and #2
    beq m2_done
    lda style
    beq m2_acid
    lda #$20
    jmp m2_wr
m2_acid:
    lda #$40
m2_wr:
    sta sid_v2_ctrl
m2_done:
    jsr redraw_all
    jmp poll

cmd_mute3:
    lda voice_mutes
    eor #4
    sta voice_mutes
    and #4
    beq m3_done
    lda #$80
    sta sid_v3_ctrl
m3_done:
    jsr redraw_all
    jmp poll

cmd_master_mute:
    lda voice_mutes
    eor #8
    sta voice_mutes
    and #8
    beq mall_done
    jsr sid_silence_all
mall_done:
    jsr redraw_all
    jmp poll

cmd_undo:
    lda undo_valid
    beq undo_done
    jsr restore_undo_buf        ; Hook 4 (undo_restore_hook)
    lda #0
    sta undo_valid
    inc score_rev
    lda #PROD_UNDO
    sta prod_status
    jsr redraw_all
undo_done:
    jmp poll

cmd_keep:
    lda undo_valid
    bne keep_ok
    lda accepted_edits
    beq keep_done
keep_ok:
    lda #0
    sta undo_valid
    inc kept_count
    lda #PROD_KEEP
    sta prod_status
    jsr redraw_all
keep_done:
    jmp poll

cmd_late_probe:
    lda #CAND_READY
    sta cand_state
    lda #8
    sta cand_slice
    lda session_id
    sta cand_session
    lda score_rev
    sta cand_rev
    lda cur_bar
    sta cand_target_bar
    lda #OP_FILTER_LIFT
    sta cand_op
    jsr redraw_all
    jmp poll

cmd_bass_probe:
    lda #CAND_READY
    sta cand_state
    lda #8
    sta cand_slice
    lda session_id
    sta cand_session
    lda score_rev
    sta cand_rev
    lda cur_bar
    cmp #255
    beq bp_sat
    clc
    adc #1
bp_sat:
    sta cand_target_bar
    lda #OP_BASS_OCT_MUT
    sta cand_op
    jsr redraw_all
    jmp poll

; --- State reset helpers ---

clear_arr_and_undo:
    ldx #5
    lda #0
cau_loop:
    sta arr_state,x
    sta undo_buf,x
    dex
    bpl cau_loop
    rts

restore_undo_buf:
    ldx #5
rub_loop:
    lda undo_buf,x
    sta arr_state,x
    dex
    bpl rub_loop
    rts

clear_take_state:
    lda #0
    sta cur_bar
    sta cur_step
    sta auto_active
    sta finished
    inc session_id
    sta score_rev
    sta attempts_used
    sta accepted_edits
    sta meaningful_edits
    sta rej_stale
    sta rej_late
    sta rej_lock
    sta undo_valid
    sta kept_count
    sta prod_status
    sta last_commit_op
    sta last_accent_flag
    sta last_active_mask
    sta cand_state
    sta cand_slice
    sta cand_session
    sta cand_rev
    sta cand_target_bar
    sta cand_op
    sta cand_best_lo
    sta cand_best_hi
    jsr clear_arr_and_undo
    jsr sid_silence_all
    rts

; --- SID silence all (strict gate-off + vol 0, zero stuck notes) ---

sid_silence_all:
    lda #$20
    sta sid_v1_ctrl
    lda #$40
    sta sid_v2_ctrl
    lda #$80
    sta sid_v3_ctrl
    lda #$10
    sta sid_mode_vol
    rts

; --- Core 16th-note sequencer tick + non-blocking producer slice ---

step_tick:
    ; 1. Atomic bar-boundary commit check on step == 0, bar > 0.
    lda cur_step
    bne st_skip_commit
    lda cur_bar
    beq st_skip_commit
    jsr validate_and_commit
st_skip_commit:

    ; 2. Compute current section index: brief * 4 + (cur_bar >> 2).
    lda cur_bar
    cmp #16
    bcc st_sec_ok
    lda #3
    jmp st_sec_have
st_sec_ok:
    lsr a
    lsr a
st_sec_have:
    sta cur_sec_local
    lda brief
    beq st_sec_idx_ok
    lda cur_sec_local
    clc
    adc #4
    jmp st_sec_store
st_sec_idx_ok:
    lda cur_sec_local
st_sec_store:
    sta sec_idx

    ; Load section parameters into scratch.
    tax
    lda sec_voice_mask_tbl,x
    sta s_voice_mask
    lda sec_v1_mode_tbl,x
    sta s_v1_mode
    lda sec_v2_mode_tbl,x
    sta s_v2_mode
    lda sec_v3_mode_tbl,x
    sta s_v3_mode
    lda sec_cutoff_ofs_tbl,x
    sta s_cutoff_ofs
    lda sec_accent_lvl_tbl,x
    sta s_accent_lvl

    lda #0
    sta step_active_mask
    sta step_bass_accent

    ; === Voice 1 (Bass) ===
    lda style
    beq v1_acid_w
    lda #$40
    jmp v1_wr_off
v1_acid_w:
    lda #$20
v1_wr_off:
    sta v1_wave_off
    sta sid_v1_ctrl             ; Strict gate OFF first!

    ; Check master mute, voice 1 mute, section voice mask.
    lda voice_mutes
    and #9
    bne v1_skip_near
    lda s_voice_mask
    and #1
    beq v1_skip_near

    ; Read bass_motifs[motif * 16 + cur_step].
    lda motif
    and #3
    asl a
    asl a
    asl a
    asl a
    clc
    adc cur_step
    tax
    lda bass_motifs_tbl,x
    sta bass_raw
    bmi v1_skip_near            ; Bit 7 = rest

    ; Check v1_mode (0=step&3==0, 1=step&1==0 or acc, 2=all).
    lda s_v1_mode
    beq v1_m0
    cmp #1
    beq v1_m1
    jmp v1_play
v1_m0:
    lda cur_step
    and #3
    bne v1_skip_near
    jmp v1_play
v1_m1:
    lda cur_step
    and #1
    beq v1_play
    lda bass_raw
    and #$40
    beq v1_skip_near
    jmp v1_play
v1_skip_near:
    jmp v1_skip

v1_play:
    lda bass_raw
    and #$0f
    sta note_idx
    ; Optional bass octave shift (only legal if unlocked and committed).
    lda arr_bass_shift
    beq v1_no_shift
    lda cur_step
    cmp #14
    bne v1_no_shift
    lda note_idx
    clc
    adc #7
    cmp #16
    bcc v1_sh_ok
    lda #15
v1_sh_ok:
    sta note_idx
v1_no_shift:
    ; Check bass accent: bit 6 set OR (arr_accent_boost >= 2 && step == 12).
    lda bass_raw
    and #$40
    bne v1_is_acc
    lda arr_accent_boost
    cmp #2
    bcc v1_not_acc
    lda cur_step
    cmp #12
    bne v1_not_acc
v1_is_acc:
    lda #1
    sta step_bass_accent
    jmp v1_write_regs
v1_not_acc:
    lda #0
    sta step_bass_accent

v1_write_regs:
    ldx note_idx
    lda pal_freq_lo_tbl,x
    sta sid_v1_lo
    lda pal_freq_hi_tbl,x
    sta sid_v1_hi

    lda step_bass_accent
    beq v1_norm_env
    lda #$80
    sta sid_v1_pw_lo
    lda #$02
    sta sid_v1_pw_hi
    lda #$06
    sta sid_v1_ad
    lda #$52
    sta sid_v1_sr
    jmp v1_gate_on
v1_norm_env:
    lda #$00
    sta sid_v1_pw_lo
    lda #$06
    sta sid_v1_pw_hi
    lda #$08
    sta sid_v1_ad
    lda #$31
    sta sid_v1_sr
v1_gate_on:
    lda v1_wave_off
    ora #1
    sta sid_v1_ctrl
    lda step_active_mask
    ora #1
    sta step_active_mask
v1_skip:

    ; === Voice 2 (Lead / Stab) ===
    lda style
    beq v2_acid_w
    lda #$20
    jmp v2_wr_off
v2_acid_w:
    lda #$40
v2_wr_off:
    sta v2_wave_off
    sta sid_v2_ctrl             ; Strict gate OFF first!

    ; Compute eff_v2_mode.
    lda s_v2_mode
    sta eff_v2_mode
    bne v2_chk_m1
    lda arr_v2_bonus
    beq v2_mode_ready
    lda cur_bar
    cmp #4
    bcc v2_mode_ready
    lda #1
    sta eff_v2_mode
    jmp v2_mode_ready
v2_chk_m1:
    cmp #1
    bne v2_mode_ready
    lda arr_v2_bonus
    beq v2_mode_ready
    lda brief
    cmp #1
    bne v2_prom2
    lda cur_sec_local
    cmp #2
    beq v2_mode_ready
v2_prom2:
    lda #2
    sta eff_v2_mode
v2_mode_ready:
    lda voice_mutes
    and #10                     ; bit 1 | bit 3
    bne v2_skip
    lda s_voice_mask
    and #2
    beq v2_skip
    lda eff_v2_mode
    beq v2_skip

    ; Read lead_motifs[motif * 16 + cur_step].
    lda motif
    and #3
    asl a
    asl a
    asl a
    asl a
    clc
    adc cur_step
    tax
    lda lead_motifs_tbl,x
    sta lead_raw
    bmi v2_skip

    lda eff_v2_mode
    cmp #1
    bne v2_play
    lda cur_step
    cmp #8
    bcc v2_skip

v2_play:
    lda lead_raw
    and #$0f
    tax
    lda pal_freq_lo_tbl,x
    sta sid_v2_lo
    lda pal_freq_hi_tbl,x
    sta sid_v2_hi
    lda #$80
    sta sid_v2_pw_lo
    lda lead_raw
    and #$40
    beq v2_norm_pw
    lda #$03
    jmp v2_wr_pw
v2_norm_pw:
    lda #$05
v2_wr_pw:
    sta sid_v2_pw_hi
    lda #$07
    sta sid_v2_ad
    lda #$21
    sta sid_v2_sr
    lda v2_wave_off
    ora #1
    sta sid_v2_ctrl
    lda step_active_mask
    ora #2
    sta step_active_mask
v2_skip:

    ; === Voice 3 (Percussion) ===
    lda style
    and #1
    asl a
    asl a
    asl a
    asl a
    clc
    adc cur_step
    tax
    lda perc_patterns_tbl,x
    sta raw_perc

    ; Compute eff_v3_mode.
    lda s_v3_mode
    sta eff_v3_mode
    beq v3_mode_ok
    lda arr_v3_trim
    beq v3_mode_ok
    lda eff_v3_mode
    cmp #2
    bcc v3_mode_ok
    sec
    sbc #1
    sta eff_v3_mode
v3_mode_ok:
    lda #PERC_REST
    sta perc_hit
    lda eff_v3_mode
    beq v3_hit_ok
    cmp #1
    beq v3_hats_only
    cmp #2
    beq v3_no_snare
    lda raw_perc
    sta perc_hit
    jmp v3_hit_ok
v3_hats_only:
    lda raw_perc
    cmp #PERC_HAT
    bcc v3_hit_ok
    sta perc_hit
    jmp v3_hit_ok
v3_no_snare:
    lda raw_perc
    cmp #PERC_SNARE
    beq v3_hit_ok
    sta perc_hit
v3_hit_ok:
    lda perc_hit
    cmp #PERC_KICK
    beq v3_w_tri
    lda #$80
    jmp v3_wr_off
v3_w_tri:
    lda #$10
v3_wr_off:
    sta v3_wave_off
    sta sid_v3_ctrl             ; Strict gate OFF first!

    lda voice_mutes
    and #12                     ; bit 2 | bit 3
    bne v3_skip
    lda s_voice_mask
    and #4
    beq v3_skip
    lda perc_hit
    beq v3_skip

    tax
    lda perc_flo_tbl,x
    sta sid_v3_lo
    lda perc_fhi_tbl,x
    sta sid_v3_hi
    lda perc_ad_tbl,x
    sta sid_v3_ad
    lda #$00
    sta sid_v3_sr
    lda v3_wave_off
    ora #1
    sta sid_v3_ctrl
    lda step_active_mask
    ora #4
    sta step_active_mask
v3_skip:

    ; === Shared Filter ($D415..$D418) calibrated for 6581 vs 8580 ===
    jsr write_sid_filter

    lda step_bass_accent
    sta last_accent_flag
    lda step_active_mask
    sta last_active_mask

    ; 3. Non-blocking bounded producer step (cur_bar < 15).
    lda cur_bar
    cmp #15
    bcs st_after_near
    lda engine
    cmp #ENGINE_RULES
    beq st_prod_rules
    cmp #ENGINE_NATIVE
    beq st_prod_native
st_after_near:
    jmp st_after_prod

st_prod_rules:
    lda cur_step
    cmp #1
    bne st_after_near
    lda cand_state
    bne st_after_near
    lda attempts_used
    cmp #MAX_ATTEMPTS
    bcs st_after_near
    jsr rules_propose
    sta cand_op
    lda #CAND_READY
    sta cand_state
    lda #8
    sta cand_slice
    lda session_id
    sta cand_session
    lda score_rev
    sta cand_rev
    lda cur_bar
    clc
    adc #1
    sta cand_target_bar
    inc attempts_used
    lda #PROD_STEP
    sta prod_status
    jmp st_after_prod

st_prod_native:
    lda cur_step
    cmp #1
    bne st_nat_slice
    lda cand_state
    bne st_nat_slice
    lda attempts_used
    cmp #MAX_ATTEMPTS
    bcs st_nat_slice
    jsr extract_features
    lda #CAND_COMP
    sta cand_state
    lda #0
    sta cand_slice
    sta cand_op
    sta cand_best_lo
    lda #$80                    ; i16::MIN = $8000
    sta cand_best_hi
    lda session_id
    sta cand_session
    lda score_rev
    sta cand_rev
    lda cur_bar
    clc
    adc #1
    sta cand_target_bar
st_nat_slice:
    lda cand_state
    cmp #CAND_COMP
    bne st_after_prod
    jsr run_native_slice

st_after_prod:
    ; 4. Advance step/bar clock; silence cleanly at bar 16 completion.
    inc cur_step
    lda cur_step
    cmp #16
    bcc st_clock_done
    lda #0
    sta cur_step
    inc cur_bar
    lda cur_bar
    cmp #16
    bcc st_clock_done
    lda #1
    sta finished
    lda #0
    sta auto_active
    lda #PROD_DONE
    sta prod_status
    jsr sid_silence_all
st_clock_done:
    rts

; --- Calibrated 6581 vs 8580 shared SID filter writer ---

write_sid_filter:
    ; Copy active 6-byte chip calibration into cal_base..cal_acc_res.
    lda sid_model
    and #1
    bne wsf_load_8580
    ldx #5
wsf_cp_6581:
    lda sid_cal_6581,x
    sta cal_base,x
    dex
    bpl wsf_cp_6581
    jmp wsf_cal_ready
wsf_load_8580:
    ldx #5
wsf_cp_8580:
    lda sid_cal_8580,x
    sta cal_base,x
    dex
    bpl wsf_cp_8580
wsf_cal_ready:

    ; eff_acc_lvl = min(s_accent_lvl + arr_accent_boost, 5).
    lda s_accent_lvl
    clc
    adc arr_accent_boost
    cmp #6
    bcc wsf_acc_ok
    lda #5
wsf_acc_ok:
    sta eff_acc_lvl

    ; ramp = (bar & 3) * (4 if 6581 else 3).
    lda cur_bar
    and #3
    sta tmp_val
    lda sid_model
    and #1
    bne wsf_ramp_8580
    lda tmp_val
    asl a
    asl a
    jmp wsf_ramp_ok
wsf_ramp_8580:
    lda tmp_val
    asl a
    clc
    adc tmp_val
wsf_ramp_ok:
    sta tmp_ramp

    ; fc = cal_base + s_cutoff_ofs + arr_cutoff_bias + tmp_ramp (+ accent jump).
    lda cal_base
    clc
    adc s_cutoff_ofs
    bcs wsf_fc_clamp
    clc
    adc arr_cutoff_bias
    bcs wsf_fc_clamp
    clc
    adc tmp_ramp
    bcs wsf_fc_clamp
    sta tmp_fc
    lda step_bass_accent
    beq wsf_fc_chk_cap
    lda eff_acc_lvl
    asl a
    asl a
    clc
    adc cal_acc_jump
    bcs wsf_fc_clamp
    clc
    adc tmp_fc
    bcs wsf_fc_clamp
    sta tmp_fc
wsf_fc_chk_cap:
    lda tmp_fc
    cmp cal_fc_cap
    bcc wsf_fc_ready
wsf_fc_clamp:
    lda cal_fc_cap
    sta tmp_fc
wsf_fc_ready:

    ; res = min(cal_res_base + eff_acc_lvl + (acc ? cal_acc_res : 0), cal_res_cap).
    lda cal_res_base
    clc
    adc eff_acc_lvl
    sta tmp_res
    lda step_bass_accent
    beq wsf_res_cap
    lda tmp_res
    clc
    adc cal_acc_res
    sta tmp_res
wsf_res_cap:
    lda tmp_res
    cmp cal_res_cap
    bcc wsf_res_ok
    lda cal_res_cap
wsf_res_ok:
    asl a
    asl a
    asl a
    asl a
    ora #1                      ; V1 bass always routed through filter
    sta tmp_res_filt

    lda arr_filter_v2
    bne wsf_route_v2
    lda cur_sec_local
    beq wsf_route_done
wsf_route_v2:
    lda tmp_res_filt
    ora #2                      ; Route V2 lead through shared filter
    sta tmp_res_filt
wsf_route_done:

    ; mode_vol: $10 if master muted, $3f if 8580 + ELECTRO + sec>=1, else $1f.
    lda voice_mutes
    and #8
    bne wsf_vol_muted
    lda sid_model
    and #1
    beq wsf_vol_lp
    lda style
    and #1
    beq wsf_vol_lp
    lda cur_sec_local
    beq wsf_vol_lp
    lda #$3f
    jmp wsf_write_all
wsf_vol_muted:
    lda #$10
    jmp wsf_write_all
wsf_vol_lp:
    lda #$1f
wsf_write_all:
    sta tmp_mode_vol

    lda cur_step
    and #7
    sta sid_fc_lo
    lda tmp_fc
    sta sid_fc_hi
    sta last_fc_hi
    lda tmp_res_filt
    sta sid_res_filt
    sta last_res_filt
    lda tmp_mode_vol
    sta sid_mode_vol
    rts

; --- Atomic candidate validator and committer ---

validate_and_commit:
    lda cand_state
    cmp #CAND_READY
    beq vc_proceed
    rts
vc_proceed:
    lda #CAND_NONE
    sta cand_state

    ; 1. Session + revision freshness check.
    lda cand_session
    cmp session_id
    bne vc_stale
    lda cand_rev
    cmp score_rev
    bne vc_stale

    ; 2. Timing check: cand_target_bar >= cur_bar.
    lda cand_target_bar
    cmp cur_bar
    bcc vc_late

    ; 3. Range check: cand_op <= 7.
    lda cand_op
    cmp #8
    bcs vc_rej_lock

    ; 4. Bass lock check (Hook 3: bass_lock_hook).
    cmp #OP_BASS_OCT_MUT
    bne vc_op_ok
    lda bass_locked
    beq vc_op_ok
vc_rej_lock:
    inc rej_lock
    lda #PROD_REJ
    sta prod_status
    rts

vc_stale:
    inc rej_stale
    lda #PROD_STAL
    sta prod_status
    rts

vc_late:
    inc rej_late
    lda #PROD_LATE
    sta prod_status
    rts

vc_op_ok:
    ; Snapshot current arr_state into undo_buf and temp next_arr.
    ldx #5
vc_snap:
    lda arr_state,x
    sta undo_buf,x
    sta next_arr,x
    dex
    bpl vc_snap

    lda cand_op
    cmp #OP_HOLD
    bne vc_not_hold
    jmp vc_apply_done
vc_not_hold:
    cmp #OP_FILTER_LIFT
    beq vc_op_flift
    cmp #OP_ACCENT_BITE
    beq vc_op_acc
    cmp #OP_ADD_LEAD_STAB
    beq vc_op_lead
    cmp #OP_SPACE_STRIP
    beq vc_op_strip
    cmp #OP_REBUILD_SURGE
    beq vc_op_surge
    cmp #OP_FILTER_TUCK
    beq vc_op_tuck
    ; OP_BASS_OCT_MUT
    lda #1
    sta next_arr+5
    jmp vc_apply_done

vc_op_flift:
    lda next_arr+0
    clc
    adc #8
    cmp #33
    bcc vc_fl_ok
    lda #32
vc_fl_ok:
    sta next_arr+0
    lda #1
    sta next_arr+4
    jmp vc_apply_done

vc_op_acc:
    lda next_arr+1
    clc
    adc #1
    cmp #3
    bcc vc_ac_ok
    lda #2
vc_ac_ok:
    sta next_arr+1
    jmp vc_apply_done

vc_op_lead:
    lda #1
    sta next_arr+2
    sta next_arr+4
    jmp vc_apply_done

vc_op_strip:
    lda #1
    sta next_arr+3
    lda next_arr+0
    sec
    sbc #6
    bcs vc_st_ok
    lda #0
vc_st_ok:
    sta next_arr+0
    jmp vc_apply_done

vc_op_surge:
    lda #0
    sta next_arr+3
    lda #1
    sta next_arr+2
    lda #2
    sta next_arr+1
    lda next_arr+0
    clc
    adc #12
    cmp #41
    bcc vc_sg_ok
    lda #40
vc_sg_ok:
    sta next_arr+0
    jmp vc_apply_done

vc_op_tuck:
    lda next_arr+0
    sec
    sbc #8
    bcs vc_tk0_ok
    lda #0
vc_tk0_ok:
    sta next_arr+0
    lda next_arr+1
    beq vc_apply_done
    sec
    sbc #1
    sta next_arr+1

vc_apply_done:
    ; Copy next_arr -> arr_state and check if any byte changed.
    lda #0
    sta tmp_changed
    ldx #5
vc_copy:
    lda next_arr,x
    cmp undo_buf,x
    beq vc_same
    inc tmp_changed
vc_same:
    sta arr_state,x
    dex
    bpl vc_copy

    lda #1
    sta undo_valid
    inc score_rev
    lda cand_op
    sta last_commit_op
    beq vc_chk_mean
    inc accepted_edits
vc_chk_mean:
    lda tmp_changed
    beq vc_set_comm
    inc meaningful_edits
vc_set_comm:
    lda #PROD_COMM
    sta prod_status
    rts

; --- Rules-only producer (ENGINE_RULES) ---

rules_propose:
    lda cur_bar
    clc
    adc #1
    sta rp_next_bar
    lsr a
    lsr a
    sta rp_next_sec
    lda cur_bar
    eor seed
    and #1
    sta rp_parity

    lda brief
    bne rp_drop

    ; Brief 0: SLOW TENSION
    lda rp_next_sec
    beq rp_s0
    cmp #1
    beq rp_s1
    cmp #2
    beq rp_s2
    lda rp_next_bar
    cmp #14
    bcs rp_ret_tuck
    lda #OP_HOLD
    rts
rp_ret_tuck:
    lda #OP_FILTER_TUCK
    rts
rp_s0:
    lda rp_parity
    beq rp_ret_flift
    lda #OP_HOLD
    rts
rp_s1:
    lda rp_next_bar
    cmp #4
    beq rp_ret_lead
    lda #OP_FILTER_LIFT
    rts
rp_s2:
    lda rp_parity
    beq rp_ret_acc
    lda #OP_FILTER_LIFT
    rts

rp_drop:
    ; Brief 1: DROP REBUILD
    lda rp_next_sec
    beq rp_d0
    cmp #1
    beq rp_d1
    cmp #2
    beq rp_ret_strip
    lda rp_next_bar
    cmp #12
    beq rp_ret_surge
    lda rp_parity
    beq rp_ret_acc
    lda #OP_FILTER_LIFT
    rts
rp_d0:
    lda rp_parity
    beq rp_ret_flift
    lda #OP_HOLD
    rts
rp_d1:
    lda rp_next_bar
    cmp #4
    beq rp_ret_lead
    lda rp_parity
    beq rp_ret_acc
rp_ret_flift:
    lda #OP_FILTER_LIFT
    rts
rp_ret_lead:
    lda #OP_ADD_LEAD_STAB
    rts
rp_ret_acc:
    lda #OP_ACCENT_BITE
    rts
rp_ret_strip:
    lda #OP_SPACE_STRIP
    rts
rp_ret_surge:
    lda #OP_REBUILD_SURGE
    rts

; --- Bounded 4-slice native 6510 integer MAC producer (ENGINE_NATIVE) ---

extract_features:
    lda cur_bar
    clc
    adc #1
    cmp #16
    bcc ef_nb_ok
    lda #15
ef_nb_ok:
    lsr a
    lsr a
    tax
    lda sec_phase_feat_tbl,x
    sta feat_buf+0

    lda brief
    beq ef_b0
    lda #3
    jmp ef_b_st
ef_b0:
    lda #$fd                    ; -3
ef_b_st:
    sta feat_buf+1

    lda style
    beq ef_st0
    lda #2
    jmp ef_st_st
ef_st0:
    lda #$fe                    ; -2
ef_st_st:
    sta feat_buf+2

    lda motif
    and #3
    tax
    lda motif_feat_tbl,x
    sta feat_buf+3

    lda seed
    and #7
    sec
    sbc #4
    sta feat_buf+4

    lda arr_cutoff_bias
    lsr a
    lsr a
    lsr a
    cmp #6
    bcc ef_cb_ok
    lda #5
ef_cb_ok:
    tax
    lda cutoff_headroom_tbl,x
    sta feat_buf+5

    ; popcount of last_active_mask (bits 0..2).
    lda #0
    sta tmp_val
    lda last_active_mask
    and #1
    beq ef_p1
    inc tmp_val
ef_p1:
    lda last_active_mask
    and #2
    beq ef_p2
    inc tmp_val
ef_p2:
    lda last_active_mask
    and #4
    beq ef_p3
    inc tmp_val
ef_p3:
    ldx tmp_val
    lda voice_dens_feat_tbl,x
    sta feat_buf+6

    lda bass_locked
    beq ef_lk0
    lda #$fd                    ; -3
    jmp ef_lk_st
ef_lk0:
    lda #3
ef_lk_st:
    sta feat_buf+7
    rts

run_native_slice:
    lda cand_slice
    sta cur_eval_op
    jsr eval_one_op

    inc cand_slice
    lda #PROD_STEP
    sta prod_status
    lda cand_slice
    cmp #8
    bcc rns_done
    lda #CAND_READY
    sta cand_state
    inc attempts_used
rns_done:
    rts

eval_one_op:
    ldx cur_eval_op
    ; Initialize signed 16-bit acc with sign-extended prod_bias[op].
    lda prod_bias_tbl,x
    sta acc_lo
    bpl eoo_bpos
    lda #$ff
    jmp eoo_bhi
eoo_bpos:
    lda #0
eoo_bhi:
    sta acc_hi

    ; w_off = op * 8
    lda cur_eval_op
    asl a
    asl a
    asl a
    sta w_off
    lda #0
    sta feat_idx

eoo_loop:
    ldx feat_idx
    lda feat_buf,x
    sta mul_b
    ldy w_off
    lda prod_weights_tbl,y
    sta mul_a
    jsr mac_s8_s8
    inc w_off
    inc feat_idx
    lda feat_idx
    cmp #8
    bne eoo_loop

    ; Strict signed 16-bit compare: if acc > cand_best then update.
    sec
    lda cand_best_lo
    sbc acc_lo
    lda cand_best_hi
    sbc acc_hi
    bvc eoo_cmp_nov
    eor #$80
eoo_cmp_nov:
    bpl eoo_not_better
    lda acc_lo
    sta cand_best_lo
    lda acc_hi
    sta cand_best_hi
    lda cur_eval_op
    sta cand_op
eoo_not_better:
    rts

; Signed 8x8 -> 16-bit multiply-accumulate: acc += (i8)mul_a * (i8)mul_b
mac_s8_s8:
    lda mul_a
    eor mul_b
    sta mul_sign

    lda mul_a
    bpl abs_a_ok
    eor #$ff
    clc
    adc #1
abs_a_ok:
    sta abs_a

    lda mul_b
    bpl abs_b_ok
    eor #$ff
    clc
    adc #1
abs_b_ok:
    sta abs_b

    lda #0
    ldx #8
    lsr abs_b
mul_loop:
    bcc mul_skip
    clc
    adc abs_a
mul_skip:
    ror a
    ror abs_b
    dex
    bne mul_loop
    sta prod_hi
    lda abs_b
    sta prod_lo

    lda mul_sign
    bpl mac_add
    sec
    lda #0
    sbc prod_lo
    sta prod_lo
    lda #0
    sbc prod_hi
    sta prod_hi

mac_add:
    clc
    lda acc_lo
    adc prod_lo
    sta acc_lo
    lda acc_hi
    adc prod_hi
    sta acc_hi
    rts

; --- Warm-phosphor VIC-II 40x25 HUD redraw ---

redraw_all:
    jsr draw_mode_row
    jsr draw_clock_row
    jsr draw_filter_row
    jsr draw_lane1_row
    jsr draw_lane2_row
    jsr draw_lane3_row
    jsr draw_prod_row
    jsr draw_arc_row
    rts

; Changing-region HUD update during sequencer ticks: skips unchanged mode row
; and unchanged lane text, updating only clock/filter/prod/arc and playhead color.
redraw_tick_hud:
    jsr draw_clock_row
    jsr draw_filter_row
    jsr draw_prod_row
    jsr draw_arc_row
    jsr update_playheads
    rts

update_playheads:
    ; Restore previous step column color across all 3 lanes, highlight cur_step white.
    lda cur_step
    sec
    sbc #1
    and #15
    tax
    lda #8
    sta col_lane1+10,x
    lda #7
    sta col_lane2+10,x
    lda #8
    sta col_lane3+10,x
    ldx cur_step
    lda #1
    sta col_lane1+10,x
    sta col_lane2+10,x
    sta col_lane3+10,x
    rts

; Clear 32-byte row_buf with spaces ($20).
clear_row_buf:
    ldx #hud_width-1
    lda #32
crb_loop:
    sta row_buf,x
    dex
    bpl crb_loop
    rts

; Write A (mod 100) as 2 decimal screen codes into row_buf[X], row_buf[X+1].
put_dec2:
    stx tmp_pos
pd_mod:
    cmp #100
    bcc pd_div
    sec
    sbc #100
    jmp pd_mod
pd_div:
    ldy #0
pd_tens:
    cmp #10
    bcc pd_wr
    sec
    sbc #10
    iny
    jmp pd_tens
pd_wr:
    sta tmp_val
    ldx tmp_pos
    tya
    clc
    adc #48
    sta row_buf,x
    lda tmp_val
    clc
    adc #48
    sta row_buf+1,x
    rts

; Write A as 2 hex screen codes into row_buf[X], row_buf[X+1].
put_hex2:
    sta tmp_val
    stx tmp_pos
    lsr a
    lsr a
    lsr a
    lsr a
    tay
    lda hex_sc_tbl,y
    ldx tmp_pos
    sta row_buf,x
    lda tmp_val
    and #$0f
    tay
    lda hex_sc_tbl,y
    ldx tmp_pos
    sta row_buf+1,x
    rts

draw_mode_row:
    jsr clear_row_buf
    ; Style (0..4)
    lda style
    and #1
    beq dm_acid
    ldx #0
dm_el:
    lda str_elec,x
    sta row_buf,x
    inx
    cpx #5
    bne dm_el
    jmp dm_brief
dm_acid:
    ldx #0
dm_ac:
    lda str_acid,x
    sta row_buf,x
    inx
    cpx #5
    bne dm_ac

dm_brief:
    lda brief
    and #1
    beq dm_slow
    ldx #0
dm_dr:
    lda str_drop,x
    sta row_buf+5,x
    inx
    cpx #5
    bne dm_dr
    jmp dm_sid
dm_slow:
    ldx #0
dm_sl:
    lda str_slow,x
    sta row_buf+5,x
    inx
    cpx #5
    bne dm_sl

dm_sid:
    lda sid_model
    and #1
    beq dm_6581
    ldx #0
dm_85:
    lda str_8580,x
    sta row_buf+10,x
    inx
    cpx #5
    bne dm_85
    jmp dm_eng
dm_6581:
    ldx #0
dm_65:
    lda str_6581,x
    sta row_buf+10,x
    inx
    cpx #5
    bne dm_65

dm_eng:
    lda engine
    asl a
    asl a
    clc
    adc engine                  ; *5
    tay
    ldx #0
dm_en:
    lda str_eng_tbl,y
    sta row_buf+15,x
    iny
    inx
    cpx #5
    bne dm_en

    ; "S" + seed + " M" + motif + " " + LK/OP
    lda #19                     ; 'S'
    sta row_buf+20
    lda seed
    and #7
    clc
    adc #48
    sta row_buf+21
    lda #13                     ; 'M'
    sta row_buf+23
    lda motif
    and #3
    clc
    adc #48
    sta row_buf+24
    lda bass_locked
    beq dm_open
    lda #12                     ; 'L'
    sta row_buf+26
    lda #11                     ; 'K'
    sta row_buf+27
    jmp dm_flush
dm_open:
    lda #15                     ; 'O'
    sta row_buf+26
    lda #16                     ; 'P'
    sta row_buf+27

dm_flush:
    ldx #hud_width-1
dm_cp:
    lda row_buf,x
    sta mode_row,x
    dex
    bpl dm_cp
    rts

draw_clock_row:
    jsr clear_row_buf
    ; "BAR 01/16 ST 01 "
    ldx #15
dc_pre:
    lda str_clock_pre,x
    sta row_buf,x
    dex
    bpl dc_pre

    lda cur_bar
    cmp #16
    bcc dc_bar_ok
    lda #16
    jmp dc_bar_wr
dc_bar_ok:
    clc
    adc #1
dc_bar_wr:
    ldx #4
    jsr put_dec2

    lda cur_step
    clc
    adc #1
    ldx #13
    jsr put_dec2

    ; Section label at 16..20 (0=INTRO,1=LIFT,2=TENS,3=BREAK,4=REPR,5=DONE)
    lda finished
    beq dc_not_done
    lda #5
    jmp dc_sec_wr
dc_not_done:
    lda cur_bar
    lsr a
    lsr a
    beq dc_sec_wr               ; 0 -> INTRO
    cmp #1
    beq dc_sec_wr               ; 1 -> LIFT
    cmp #2
    beq dc_sec2
    lda #4                      ; REPR
    jmp dc_sec_wr
dc_sec2:
    lda brief
    beq dc_tens
    lda #3                      ; BREAK
    jmp dc_sec_wr
dc_tens:
    lda #2                      ; TENS
dc_sec_wr:
    sta tmp_val
    asl a
    asl a
    clc
    adc tmp_val                 ; *5
    tay
    ldx #0
dc_sec_cp:
    lda str_sec_tbl,y
    sta row_buf+16,x
    iny
    inx
    cpx #5
    bne dc_sec_cp

    ; Run state at 22..25 (0=IDLE,1=AUTO,2=STOP,3=DONE)
    lda finished
    beq dc_r_chk_a
    lda #3
    jmp dc_r_wr
dc_r_chk_a:
    lda auto_active
    beq dc_r_chk_s
    lda #1
    jmp dc_r_wr
dc_r_chk_s:
    lda prod_status
    cmp #PROD_STOP
    bne dc_r_idle
    lda #2
    jmp dc_r_wr
dc_r_idle:
    lda #0
dc_r_wr:
    asl a
    asl a                       ; *4
    tay
    ldx #0
dc_r_cp:
    lda str_run_tbl,y
    sta row_buf+22,x
    iny
    inx
    cpx #4
    bne dc_r_cp

    ; "R" + score_rev at 27..29
    lda #18                     ; 'R'
    sta row_buf+27
    lda score_rev
    ldx #28
    jsr put_dec2

    ldx #hud_width-1
dc_flush:
    lda row_buf,x
    sta clock_row,x
    dex
    bpl dc_flush
    rts

draw_filter_row:
    jsr clear_row_buf
    ldx #24
df_pre:
    lda str_flt_pre,x
    sta row_buf,x
    dex
    bpl df_pre

    lda sid_model
    and #1
    beq df_65
    ldx #0
df_85_cp:
    lda str_8580,x
    sta row_buf+4,x
    inx
    cpx #4
    bne df_85_cp
    jmp df_mode
df_65:
    ldx #0
df_65_cp:
    lda str_6581,x
    sta row_buf+4,x
    inx
    cpx #4
    bne df_65_cp

df_mode:
    lda #12                     ; 'L'
    sta row_buf+9
    lda sid_model
    and #1
    beq df_lp
    lda style
    and #1
    beq df_lp
    lda cur_bar
    cmp #4
    bcc df_lp
    lda #2                      ; 'B'
    jmp df_mode_st
df_lp:
    lda #16                     ; 'P'
df_mode_st:
    sta row_buf+10

    lda last_fc_hi
    ldx #16
    jsr put_hex2
    lda last_res_filt
    ldx #23
    jsr put_hex2

    lda last_accent_flag
    beq df_flush
    ldx #0
df_acc_cp:
    lda str_acc_tag,x
    sta row_buf+26,x
    inx
    cpx #4
    bne df_acc_cp

df_flush:
    ldx #hud_width-1
df_cp:
    lda row_buf,x
    sta filter_row,x
    dex
    bpl df_cp
    rts

draw_lane1_row:
    jsr clear_row_buf
    ldx #9
dl1_pre:
    lda str_v1_pre,x
    sta row_buf,x
    dex
    bpl dl1_pre

    lda motif
    and #3
    asl a
    asl a
    asl a
    asl a
    sta tmp_off
    ldx #0
dl1_st:
    ldy tmp_off
    lda bass_motifs_tbl,y
    bmi dl1_rest
    and #$40
    bne dl1_acc
    lda #15                     ; 'O'
    ldy #8
    jmp dl1_wr
dl1_acc:
    lda #24                     ; 'X'
    ldy #10
    jmp dl1_wr
dl1_rest:
    lda #46                     ; '.'
    ldy #9
dl1_wr:
    sta row_buf+10,x
    tya
    cpx cur_step
    bne dl1_col_st
    lda #1                      ; White playhead cursor
dl1_col_st:
    sta col_lane1+10,x
    inc tmp_off
    inx
    cpx #16
    bne dl1_st

    lda #29                     ; ']'
    sta row_buf+26
    lda voice_mutes
    and #9
    beq dl1_on
    lda #13                     ; 'M'
    sta row_buf+28
    lda #20                     ; 'T'
    sta row_buf+29
    jmp dl1_flush
dl1_on:
    lda #15                     ; 'O'
    sta row_buf+28
    lda #14                     ; 'N'
    sta row_buf+29
dl1_flush:
    ldx #hud_width-1
dl1_cp:
    lda row_buf,x
    sta lane1_row,x
    dex
    bpl dl1_cp
    rts

draw_lane2_row:
    jsr clear_row_buf
    ldx #9
dl2_pre:
    lda str_v2_pre,x
    sta row_buf,x
    dex
    bpl dl2_pre

    lda motif
    and #3
    asl a
    asl a
    asl a
    asl a
    sta tmp_off
    ldx #0
dl2_st:
    ldy tmp_off
    lda lead_motifs_tbl,y
    bmi dl2_rest
    and #$40
    bne dl2_acc
    lda #15                     ; 'O'
    ldy #7
    jmp dl2_wr
dl2_acc:
    lda #24                     ; 'X'
    ldy #10
    jmp dl2_wr
dl2_rest:
    lda #46                     ; '.'
    ldy #9
dl2_wr:
    sta row_buf+10,x
    tya
    cpx cur_step
    bne dl2_col_st
    lda #1
dl2_col_st:
    sta col_lane2+10,x
    inc tmp_off
    inx
    cpx #16
    bne dl2_st

    lda #29                     ; ']'
    sta row_buf+26
    lda voice_mutes
    and #10
    beq dl2_on
    lda #13                     ; 'M'
    sta row_buf+28
    lda #20                     ; 'T'
    sta row_buf+29
    jmp dl2_flush
dl2_on:
    lda #15                     ; 'O'
    sta row_buf+28
    lda #14                     ; 'N'
    sta row_buf+29
dl2_flush:
    ldx #hud_width-1
dl2_cp:
    lda row_buf,x
    sta lane2_row,x
    dex
    bpl dl2_cp
    rts

draw_lane3_row:
    jsr clear_row_buf
    ldx #9
dl3_pre:
    lda str_v3_pre,x
    sta row_buf,x
    dex
    bpl dl3_pre

    lda style
    and #1
    asl a
    asl a
    asl a
    asl a
    sta tmp_off
    ldx #0
dl3_st:
    ldy tmp_off
    lda perc_patterns_tbl,y
    tay
    lda perc_char_tbl,y
    sta row_buf+10,x
    lda perc_col_tbl,y
    cpx cur_step
    bne dl3_col_st
    lda #1
dl3_col_st:
    sta col_lane3+10,x
    inc tmp_off
    inx
    cpx #16
    bne dl3_st

    lda #29                     ; ']'
    sta row_buf+26
    lda voice_mutes
    and #12
    beq dl3_on
    lda #13                     ; 'M'
    sta row_buf+28
    lda #20                     ; 'T'
    sta row_buf+29
    jmp dl3_flush
dl3_on:
    lda #15                     ; 'O'
    sta row_buf+28
    lda #14                     ; 'N'
    sta row_buf+29
dl3_flush:
    ldx #hud_width-1
dl3_cp:
    lda row_buf,x
    sta lane3_row,x
    dex
    bpl dl3_cp
    rts

draw_prod_row:
    jsr clear_row_buf
    ldx #29
dpr_pre:
    lda str_prod_pre,x
    sta row_buf,x
    dex
    bpl dpr_pre

    lda prod_status
    cmp #10
    bcc dpr_st_ok
    lda #9
dpr_st_ok:
    asl a
    asl a                       ; *4
    tay
    ldx #0
dpr_st_cp:
    lda str_pstat_tbl,y
    sta row_buf+5,x
    iny
    inx
    cpx #4
    bne dpr_st_cp

    lda last_commit_op
    and #7
    clc
    adc #48
    sta row_buf+13

    lda meaningful_edits
    ldx #18
    jsr put_dec2

    lda attempts_used
    ldx #25
    jsr put_dec2

    ldx #hud_width-1
dpr_flush:
    lda row_buf,x
    sta prod_row,x
    dex
    bpl dpr_flush
    rts

draw_arc_row:
    jsr clear_row_buf
    lda brief
    and #1
    beq dar_slow
    ldx #22
dar_dr_cp:
    lda str_arc_drop,x
    sta row_buf,x
    dex
    bpl dar_dr_cp
    jmp dar_cnts
dar_slow:
    ldx #22
dar_sl_cp:
    lda str_arc_slow,x
    sta row_buf,x
    dex
    bpl dar_sl_cp

dar_cnts:
    lda #19                     ; 'S'
    sta row_buf+23
    lda rej_stale
    cmp #10
    bcc dar_s_ok
    lda #9
dar_s_ok:
    clc
    adc #48
    sta row_buf+24

    lda #12                     ; 'L'
    sta row_buf+26
    lda rej_late
    cmp #10
    bcc dar_l_ok
    lda #9
dar_l_ok:
    clc
    adc #48
    sta row_buf+27

    lda #11                     ; 'K'
    sta row_buf+29
    lda rej_lock
    cmp #10
    bcc dar_k_ok
    lda #9
dar_k_ok:
    clc
    adc #48
    sta row_buf+30

    ldx #hud_width-1
dar_flush:
    lda row_buf,x
    sta arc_row,x
    dex
    bpl dar_flush
    rts

; --- Read-only tables ---

pal_freq_lo_tbl:
    .byte $a9, $e0, $5a, $e2, $7b, $cf, $85, $51
    .byte $b4, $c4, $f7, $0a, $a2, $67, $ed, $13
pal_freq_hi_tbl:
    .byte $03, $03, $04, $04, $05, $05, $06, $07
    .byte $08, $09, $0a, $0d, $0e, $11, $15, $1a

bass_motifs_tbl:
    ; M0 (Dev A - Phrygian Acid)
    .byte $40,$80,$00,$07,$41,$80,$00,$02,$40,$07,$80,$04,$41,$80,$07,$00
    ; M1 (Dev B - Dorian Electro)
    .byte $40,$80,$80,$02,$03,$80,$44,$80,$00,$80,$06,$80,$47,$06,$04,$80
    ; M2 (Held-out A - Aeolian Hypnotic)
    .byte $42,$02,$80,$06,$45,$80,$04,$02,$40,$80,$07,$06,$45,$04,$80,$02
    ; M3 (Held-out B - Fifths Industrial)
    .byte $40,$80,$04,$80,$47,$04,$80,$00,$44,$80,$07,$80,$46,$80,$04,$00

lead_motifs_tbl:
    .byte $80,$80,$0c,$80,$80,$80,$0d,$80,$80,$80,$4e,$80,$80,$80,$0c,$0b
    .byte $80,$0c,$80,$80,$4d,$80,$80,$0e,$80,$80,$0f,$80,$80,$0e,$80,$0c
    .byte $0d,$80,$80,$0f,$80,$80,$4e,$80,$0c,$80,$80,$0e,$80,$4d,$80,$0b
    .byte $80,$80,$4e,$80,$80,$0c,$80,$80,$80,$80,$4f,$80,$80,$0e,$80,$0c

perc_patterns_tbl:
    ; ACID (4-on-floor)
    .byte 1,0,3,0,1,0,3,3,1,0,3,0,2,0,4,3
    ; ELECTRO (syncopated)
    .byte 1,0,3,1,2,0,3,0,0,3,1,0,2,0,4,3

perc_flo_tbl: .byte $00, $20, $00, $00, $00
perc_fhi_tbl: .byte $00, $05, $26, $68, $5c
perc_ad_tbl:  .byte $00, $04, $06, $02, $08
perc_char_tbl: .byte 46, 11, 19, 8, 15  ; '.', 'K', 'S', 'H', 'O'
perc_col_tbl:  .byte 9,  10, 7,  8, 7

; Section shapes: brief 0 (0..3) = SLOW TENSION, brief 1 (4..7) = DROP REBUILD.
; Hook 6 (sec_voice_mask_tbl): index 6 is 3 (V3 dropped in breakdown).
sec_voice_mask_tbl: .byte 5, 7, 7, 7, 5, 7, 3, 7
sec_v1_mode_tbl:    .byte 1, 2, 2, 2, 2, 2, 0, 2
sec_v2_mode_tbl:    .byte 0, 1, 2, 2, 0, 2, 1, 2
sec_v3_mode_tbl:    .byte 1, 2, 3, 2, 2, 3, 0, 3
sec_cutoff_ofs_tbl: .byte 8, 20, 36, 28, 18, 34, 44, 48
sec_accent_lvl_tbl: .byte 1, 2, 3, 2, 2, 2, 1, 3

; Declared SID chip calibrations: [base_fc_hi, acc_jump, res_base, res_cap, fc_cap, acc_res]
; Hook 5 (sid_cal_8580).
sid_cal_6581: .byte $38, $24, $04, $09, $f8, $01
sid_cal_8580: .byte $14, $1a, $06, $0d, $e8, $02

; Feature lookup tables for bounded 6510 integer MAC producer.
sec_phase_feat_tbl:  .byte $fe, $00, $02, $03          ; -2, 0, +2, +3
motif_feat_tbl:      .byte $fe, $ff, $01, $02          ; -2, -1, +1, +2
cutoff_headroom_tbl: .byte $03, $02, $01, $00, $fe, $fd ; +3,+2,+1,0,-2,-3
voice_dens_feat_tbl: .byte $fe, $ff, $01, $02          ; -2, -1, +1, +2

; 8x8 signed producer weights (row-major op 0..7 x feat 0..7).
prod_weights_tbl:
    .byte $ff, $00, $00, $00, $fe, $fe, $01, $00 ; 0: OP_HOLD
    .byte $fe, $fe, $ff, $ff, $01, $04, $ff, $00 ; 1: OP_FILTER_LIFT
    .byte $02, $fc, $fe, $01, $02, $01, $02, $00 ; 2: OP_ACCENT_BITE
    .byte $00, $ff, $02, $02, $ff, $02, $fd, $00 ; 3: OP_ADD_LEAD_STAB
    .byte $02, $03, $00, $ff, $01, $fd, $03, $00 ; 4: OP_SPACE_STRIP
    .byte $04, $04, $01, $01, $02, $02, $01, $00 ; 5: OP_REBUILD_SURGE
    .byte $03, $fd, $01, $fe, $fe, $fc, $02, $00 ; 6: OP_FILTER_TUCK
    .byte $03, $01, $03, $02, $01, $00, $00, $06 ; 7: OP_BASS_OCT_MUT

prod_bias_tbl:
    .byte $04, $08, $06, $07, $04, $02, $03, $fa ; 4,8,6,7,4,2,3,-6

hex_sc_tbl:
    .byte 48,49,50,51,52,53,54,55,56,57, 1,2,3,4,5,6

str_acid:       sc_str "ACID "
str_elec:       sc_str "ELEC "
str_slow:       sc_str "SLOW "
str_drop:       sc_str "DROP "
str_6581:       sc_str "6581 "
str_8580:       sc_str "8580 "
str_eng_tbl:    sc_str "AUTH RULE NATV "
str_clock_pre:  sc_str "BAR 01/16 ST 01 "
str_sec_tbl:    sc_str "INTROLIFT TENS BREAKREPR DONE "
str_run_tbl:    sc_str "IDLEAUTOSTOPDONE"
str_flt_pre:    sc_str "FLT 6581 LP CUT 00 RES 00"
str_acc_tag:    sc_str "ACC!"
str_v1_pre:     sc_str "V1 BASS :["
str_v2_pre:     sc_str "V2 LEAD :["
str_v3_pre:     sc_str "V3 PERC :["
str_prod_pre:   sc_str "PROD:IDLE OP:0 ED:00 ATT:00/16"
str_pstat_tbl:  sc_str "IDLESTEPCOMMLATESTALREJ UNDOKEEPSTOPDONE"
str_arc_slow:   sc_str "ARC:[IIIILLLLTTTTRRRR] "
str_arc_drop:   sc_str "ARC:[IIIILLLLBBBBRRRR] "

; --- Contiguous inspected RAM state block (magic "NS01" + 48 state bytes) ---

ns_magic:          .byte "NS01"
cur_bar:           .byte 0
cur_step:          .byte 0
style:             .byte 0
brief:             .byte 0
sid_model:         .byte 0
engine:            .byte 0
motif:             .byte 0
seed:              .byte 0
bass_locked:       .byte 1
voice_mutes:       .byte 0
auto_active:       .byte 0
finished:          .byte 0
session_id:        .byte 1
score_rev:         .byte 0
attempts_used:     .byte 0
accepted_edits:    .byte 0
meaningful_edits:  .byte 0
rej_stale:         .byte 0
rej_late:          .byte 0
rej_lock:          .byte 0
undo_valid:        .byte 0
kept_count:        .byte 0
prod_status:       .byte 0
last_commit_op:    .byte 0
arr_state:
arr_cutoff_bias:   .byte 0
arr_accent_boost:  .byte 0
arr_v2_bonus:      .byte 0
arr_v3_trim:       .byte 0
arr_filter_v2:     .byte 0
arr_bass_shift:    .byte 0
last_accent_flag:  .byte 0
last_active_mask:  .byte 0
undo_buf:          .res 6, 0
cand_state:        .byte 0
cand_slice:        .byte 0
cand_session:      .byte 0
cand_rev:          .byte 0
cand_target_bar:   .byte 0
cand_op:           .byte 0
cand_best_lo:      .byte 0
cand_best_hi:      .byte 0
last_fc_hi:        .byte 0
last_res_filt:     .byte 0

; --- Scratch buffers (outside zero page) ---

feat_buf:          .res 8, 0
next_arr:          .res 6, 0
row_buf:           .res 32, 0
cal_base:          .byte 0
cal_acc_jump:      .byte 0
cal_res_base:      .byte 0
cal_res_cap:       .byte 0
cal_fc_cap:        .byte 0
cal_acc_res:       .byte 0

prev_joy:          .byte 0
cur_joy:           .byte 0
joy_edge:          .byte 0
cur_sec_local:     .byte 0
sec_idx:           .byte 0
s_voice_mask:      .byte 0
s_v1_mode:         .byte 0
s_v2_mode:         .byte 0
s_v3_mode:         .byte 0
s_cutoff_ofs:      .byte 0
s_accent_lvl:      .byte 0
step_active_mask:  .byte 0
step_bass_accent:  .byte 0
v1_wave_off:       .byte 0
v2_wave_off:       .byte 0
v3_wave_off:       .byte 0
bass_raw:          .byte 0
lead_raw:          .byte 0
note_idx:          .byte 0
eff_v2_mode:       .byte 0
eff_v3_mode:       .byte 0
raw_perc:          .byte 0
perc_hit:          .byte 0
eff_acc_lvl:       .byte 0
tmp_ramp:          .byte 0
tmp_fc:            .byte 0
tmp_res:           .byte 0
tmp_res_filt:      .byte 0
tmp_mode_vol:      .byte 0
tmp_changed:       .byte 0
rp_next_bar:       .byte 0
rp_next_sec:       .byte 0
rp_parity:         .byte 0
cur_eval_op:       .byte 0
w_off:             .byte 0
feat_idx:          .byte 0
mul_a:             .byte 0
mul_b:             .byte 0
mul_sign:          .byte 0
abs_a:             .byte 0
abs_b:             .byte 0
prod_lo:           .byte 0
prod_hi:           .byte 0
acc_lo:            .byte 0
acc_hi:            .byte 0
tmp_val:           .byte 0
tmp_pos:           .byte 0
tmp_off:           .byte 0
