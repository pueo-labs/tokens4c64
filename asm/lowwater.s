; Low Water C64: Chapter 1 readable village RPG, 3-voice PAL SID return theme,
; Joystick Port 2 + keyboard topic shortcuts, LW_CARD_V1 state card, LW01
; save/reopen checkpoint, and bounded 3-step native 6510 integer look-back (#3).
;
; Stock PAL 64 KiB C64 PRG loaded at $0801 (BASIC stub: 10 SYS 2061).
; Zero zero-page bytes are read or written; KERNAL zero page ($0000-$00FF)
; remains untouched. Uses standard uppercase PETSCII charset ($D018 = $14).

.setcpu "6502"
.code
.export canon_state, lw_save_magic, lw_card_v1, dig_lo, dig_hi, supply
.export lb_status, lb_ok_hook, cancel_clear_hook, save_clear_hook, newrun_clear_hook
.export clear_lookback, sid_v1_hi_tbl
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
sid_v1_ctrl  = $d404
sid_v1_ad    = $d405
sid_v1_sr    = $d406
sid_v2_lo    = $d407
sid_v2_hi    = $d408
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

map_row0     = screen + 40*4 + 4
map_row1     = screen + 40*5 + 4
map_row2     = screen + 40*6 + 4
map_row3     = screen + 40*7 + 4
col_map0     = color_ram + 40*4 + 4
col_map1     = color_ram + 40*5 + 4
col_map2     = color_ram + 40*6 + 4
col_map3     = color_ram + 40*7 + 4

stage_row    = screen + 40*9 + 4
canon_row    = screen + 40*11 + 4
dialog_row   = screen + 40*13 + 4
mode_row     = screen + 40*15 + 4
card_row     = screen + 40*17 + 4

col_stage    = color_ram + 40*9 + 4
col_canon    = color_ram + 40*11 + 4
col_dialog   = color_ram + 40*13 + 4
col_mode     = color_ram + 40*15 + 4
col_card     = color_ram + 40*17 + 4

hud_width    = 32

STAGE_ARRIVAL     = 0
STAGE_CROSSING    = 1
STAGE_GATE_CHOICE = 2
STAGE_AID_CHOICE  = 3
STAGE_RETURN      = 4
STAGE_ENDING      = 5

EVENT1_BRACE      = 1
EVENT1_RELAY      = 2
EVENT1_ANCHOR     = 3

CHOICE1_FERRY     = 1
CHOICE1_SEEDS     = 2
CHOICE2_LENT      = 1
CHOICE2_KEPT      = 2

VILLAGER_KIT      = 0
VILLAGER_NELL     = 1

WITNESS_DOCK      = 1
WITNESS_BEDS      = 2
WITNESS_CROSSING  = 4

LB_STATUS_AUTH    = 0
LB_STATUS_STEP    = 1
LB_STATUS_MLOK    = 2
LB_STATUS_LATE    = 3
LB_STATUS_ABST    = 4
LB_STATUS_CANC    = 5

HISTORY_NONE      = $ff
LB_THRESHOLD      = 4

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
    ; Standard uppercase PETSCII charset at $1000, screen at $0400.
    lda #$14
    sta vic_mem

    ; Clear screen RAM and set default mid-grey color RAM.
    ldx #0
clear_screen:
    lda #32
    .repeat 4, i
        sta screen + 248*i,x
    .endrepeat
    lda #12
    .repeat 4, i
        sta color_ram + 248*i,x
    .endrepeat
    inx
    bne clear_screen

    ; Title, divider, and static controls legend.
    label_row 1,  "LOW WATER C64 : CHAPTER 1     T4"
    label_row 2,  "================================"
    label_row 20, "JOY/,/. WALK  SPC ACT  I/O TOPIC"
    label_row 21, "B/R/A VERBS H SLIP 1/2 CH  E END"
    label_row 22, "M:ML L/F:LB X:CANC U:LATE S:SAVE"

    ldx #hud_width-1
init_hud_colors:
    lda #1
    sta color_ram + 40*1 + 4,x
    lda #3
    sta color_ram + 40*2 + 4,x
    lda #1
    sta col_stage,x
    lda #7
    sta col_canon,x
    lda #13
    sta col_dialog,x
    lda #3
    sta col_mode,x
    lda #15
    sta col_card,x
    dex
    bpl init_hud_colors

    ; Initialize full state, SID arrival theme, and first screen draw.
    lda #0
    sta model_on
    sta seed
    sta prev_joy
    lda #1
    sta revision_lo
    lda #0
    sta revision_hi
    jsr init_canonical_fields
    jsr clear_lookback
    jsr copy_save_snapshot
    jsr play_sid_theme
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

    and #$04                    ; Left
    beq chk_joy_right
    jmp cmd_walk_left
chk_joy_right:
    lda joy_edge
    and #$08                    ; Right
    beq chk_joy_fire
    jmp cmd_walk_right
chk_joy_fire:
    lda joy_edge
    and #$10                    ; Fire
    beq chk_joy_up
    jmp cmd_interact
chk_joy_up:
    lda joy_edge
    and #$01                    ; Up -> toggle villager topic
    beq chk_joy_down
    jmp cmd_toggle_topic
chk_joy_down:
    lda joy_edge
    and #$02                    ; Down -> toggle LW_CARD_V1 highlight
    beq poll
    jmp cmd_toggle_card

handle_key:
    cmp #44                     ; ',' walk left
    bne k_dot
    jmp cmd_walk_left
k_dot:
    cmp #46                     ; '.' walk right
    bne k_space
    jmp cmd_walk_right
k_space:
    cmp #32                     ; SPACE interact
    bne k_ret
    jmp cmd_interact
k_ret:
    cmp #13                     ; RETURN interact
    bne k_i
    jmp cmd_interact
k_i:
    cmp #73                     ; 'I' Kit topic
    bne k_o
    jmp cmd_topic_kit
k_o:
    cmp #79                     ; 'O' Nell topic
    bne k_g
    jmp cmd_topic_nell
k_g:
    cmp #71                     ; 'G' go to crossing
    bne k_h
    jmp cmd_go_crossing
k_h:
    cmp #72                     ; 'H' hazard slip
    bne k_b
    jmp cmd_hazard_slip
k_b:
    cmp #66                     ; 'B' Brace verb
    bne k_r
    jmp cmd_verb_brace
k_r:
    cmp #82                     ; 'R' Relay verb
    bne k_a
    jmp cmd_verb_relay
k_a:
    cmp #65                     ; 'A' Anchor verb
    bne k_1
    jmp cmd_verb_anchor
k_1:
    cmp #49                     ; '1' Choice 1 (Ferry / Lend lamp)
    bne k_2
    jmp cmd_choice_1
k_2:
    cmp #50                     ; '2' Choice 2 (Seeds / Keep lamp)
    bne k_e
    jmp cmd_choice_2
k_e:
    cmp #69                     ; 'E' Commit ending
    bne k_s
    jmp cmd_ending
k_s:
    cmp #83                     ; 'S' Save and reopen
    bne k_n
    jmp cmd_save_reopen
k_n:
    cmp #78                     ; 'N' New run
    bne k_m
    jmp cmd_new_run
k_m:
    cmp #77                     ; 'M' Toggle optional native ML look-back
    bne k_t
    jmp cmd_toggle_model
k_t:
    cmp #84                     ; 'T' Cycle seed
    bne k_l
    jmp cmd_cycle_seed
k_l:
    cmp #76                     ; 'L' One bounded 6510 look-back yield step
    bne k_f
    jmp cmd_lb_step
k_f:
    cmp #70                     ; 'F' Finish remaining look-back steps
    bne k_u
    jmp cmd_lb_finish
k_u:
    cmp #85                     ; 'U' Simulate late deadline fallback
    bne k_x
    jmp cmd_lb_late
k_x:
    cmp #88                     ; 'X' Cancel look-back
    bne k_c
    jmp cmd_cancel
k_c:
    cmp #67                     ; 'C' Toggle LW_CARD_V1 highlight
    bne k_ignore
    jmp cmd_toggle_card
k_ignore:
    jmp poll

; --- Commands ---

cmd_walk_left:
    lda pos
    beq walk_done
    dec pos
    jsr redraw_all
walk_done:
    jmp poll

cmd_walk_right:
    lda pos
    cmp #7
    bcs walk_done
    inc pos
    jsr redraw_all
    jmp poll

cmd_topic_kit:
    lda #VILLAGER_KIT
    sta villager_id
    lda witness_mask
    ora #WITNESS_DOCK
    sta witness_mask
    jsr clear_lookback
    jsr redraw_all
    jmp poll

cmd_topic_nell:
    lda #VILLAGER_NELL
    sta villager_id
    lda witness_mask
    ora #WITNESS_BEDS
    sta witness_mask
    jsr clear_lookback
    jsr redraw_all
    jmp poll

cmd_toggle_topic:
    lda villager_id
    beq cmd_topic_nell
    jmp cmd_topic_kit

cmd_toggle_card:
    lda card_highlight
    eor #1
    sta card_highlight
    jsr redraw_card_color
    jmp poll

cmd_interact:
    lda pos
    cmp #3
    bcc cmd_topic_kit
    cmp #5
    bcs cmd_topic_nell
    lda stage
    bne interact_done
    lda #STAGE_CROSSING
    sta stage
    jsr clear_lookback
    jsr redraw_all
interact_done:
    jmp poll

cmd_go_crossing:
    lda stage
    bne interact_done
    lda #STAGE_CROSSING
    sta stage
    lda #3
    sta pos
    jsr clear_lookback
    jsr redraw_all
    jmp poll

cmd_hazard_slip:
    lda stage
    cmp #STAGE_GATE_CHOICE
    bcs interact_done
    lda #STAGE_CROSSING
    sta stage
    lda retries
    cmp #9
    bcs slip_skip_inc
    inc retries
slip_skip_inc:
    jsr clear_lookback
    jsr redraw_all
    jmp poll

cmd_verb_brace:
    lda #EVENT1_BRACE
    jmp apply_verb
cmd_verb_relay:
    lda #EVENT1_RELAY
    jmp apply_verb
cmd_verb_anchor:
    lda #EVENT1_ANCHOR
apply_verb:
    sta tmp_arg
    lda stage
    cmp #STAGE_GATE_CHOICE
    bcs verb_done
    lda tmp_arg
    sta event1
    lda witness_mask
    ora #WITNESS_CROSSING
    sta witness_mask
    lda #STAGE_GATE_CHOICE
    sta stage
    jsr bump_revision
    jsr clear_lookback
    jsr redraw_all
verb_done:
    jmp poll

cmd_choice_1:
    lda #1
    jmp apply_choice
cmd_choice_2:
    lda #2
apply_choice:
    sta tmp_arg
    lda stage
    cmp #STAGE_GATE_CHOICE
    beq do_gate_choice
    cmp #STAGE_AID_CHOICE
    beq do_aid_choice
    jmp poll

do_gate_choice:
    lda tmp_arg
    sta choice1
    sta promise_id
    lda #STAGE_AID_CHOICE
    sta stage
    jsr bump_revision
    jsr clear_lookback
    jsr redraw_all
    jmp poll

do_aid_choice:
    lda tmp_arg
    sta choice2
    cmp #CHOICE2_LENT
    bne aid_kept
    lda supply
    sec
    sbc #2
    bcs store_supply
    lda #0
store_supply:
    sta supply
    jmp finish_aid
aid_kept:
    lda delay
    clc
    adc #2
    cmp #10
    bcc store_delay
    lda #9
store_delay:
    sta delay
finish_aid:
    ; history_id = (choice1 - 1) * 2 + (choice2 - 1)
    lda choice1
    sec
    sbc #1
    asl a
    sta tmp_arg
    lda choice2
    sec
    sbc #1
    clc
    adc tmp_arg
    sta history_id
    clc
    adc #1
    sta active_sid_theme
    lda #STAGE_RETURN
    sta stage
    jsr bump_revision
    jsr clear_lookback
    jsr play_sid_theme
    jsr redraw_all
    jmp poll

cmd_ending:
    lda stage
    cmp #STAGE_RETURN
    bne ending_done
    lda #STAGE_ENDING
    sta stage
    lda #1
    sta ending_reached
    jsr bump_revision
    jsr clear_lookback
    jsr redraw_all
ending_done:
    jmp poll

cmd_save_reopen:
    lda visits
    cmp #9
    bcs save_skip_inc
    inc visits
save_skip_inc:
    jsr copy_save_snapshot
    jsr restore_save_snapshot
    ; Ephemeral look-back state MUST be wiped across save/reopen.
save_clear_hook:
    jsr clear_lookback
    jsr redraw_all
    jmp poll

cmd_new_run:
    jsr bump_revision
    jsr init_canonical_fields
    ; Ephemeral look-back state MUST be wiped across new chapter runs.
newrun_clear_hook:
    jsr clear_lookback
    jsr copy_save_snapshot
    jsr play_sid_theme
    jsr redraw_all
    jmp poll

cmd_toggle_model:
    lda model_on
    eor #1
    sta model_on
    jsr clear_lookback
    jsr redraw_all
    jmp poll

cmd_cycle_seed:
    lda seed
    clc
    adc #1
    and #7
    sta seed
    jsr clear_lookback
    jsr redraw_all
    jmp poll

cmd_lb_step:
    jsr do_lb_step
    jsr redraw_all
    jmp poll

cmd_lb_finish:
    lda model_on
    bne lb_fin_loop
    jsr clear_lookback
    lda #LB_STATUS_AUTH
    sta lb_status
    jsr redraw_all
    jmp poll
lb_fin_loop:
    lda lb_step
    cmp #3
    bcs lb_fin_done
    jsr do_lb_step
    jmp lb_fin_loop
lb_fin_done:
    jsr redraw_all
    jmp poll

cmd_lb_late:
    jsr clear_lookback
    lda #LB_STATUS_LATE
    sta lb_status
    jsr redraw_all
    jmp poll

cmd_cancel:
    ; One-key cancel MUST clear all ephemeral look-back state without touching canon.
cancel_clear_hook:
    jsr clear_lookback
    lda #LB_STATUS_CANC
    sta lb_status
    jsr redraw_all
    jmp poll

; --- Bounded 3-step native 6510 integer look-back ---

do_lb_step:
    lda model_on
    bne lb_model_active
    jsr clear_lookback
    lda #LB_STATUS_AUTH
    sta lb_status
    rts
lb_model_active:
    lda lb_step
    cmp #3
    bcc lb_run_one
    rts
lb_run_one:
    jsr build_lb_features
    lda lb_step
    jsr score_one_class
    inc lb_step
    lda lb_step
    cmp #3
    bcs lb_finalize
    lda #LB_STATUS_STEP
    sta lb_status
    rts

lb_finalize:
    ; Abstain if chapter history is not yet committed (stage < 4 or history >= 4).
    lda stage
    cmp #STAGE_RETURN
    bcs lb_stage_ok
    jmp lb_abstain
lb_stage_ok:
    lda history_id
    cmp #4
    bcc lb_hist_ok
    jmp lb_abstain
lb_hist_ok:

    ; Argmax over signed 16-bit scores [0..2].
    lda #0
    sta best_idx
    lda lb_scores_lo+0
    sta best_lo
    lda lb_scores_hi+0
    sta best_hi

    ; Compare class 1 > best
    sec
    lda best_lo
    sbc lb_scores_lo+1
    lda best_hi
    sbc lb_scores_hi+1
    bvc cmp1_nv
    eor #$80
cmp1_nv:
    bpl chk_class2
    lda #1
    sta best_idx
    lda lb_scores_lo+1
    sta best_lo
    lda lb_scores_hi+1
    sta best_hi

chk_class2:
    sec
    lda best_lo
    sbc lb_scores_lo+2
    lda best_hi
    sbc lb_scores_hi+2
    bvc cmp2_nv
    eor #$80
cmp2_nv:
    bpl chk_threshold
    lda #2
    sta best_idx
    lda lb_scores_lo+2
    sta best_lo
    lda lb_scores_hi+2
    sta best_hi

chk_threshold:
    ; Require best_score >= LB_THRESHOLD (4).
    sec
    lda best_lo
    sbc #LB_THRESHOLD
    lda best_hi
    sbc #0
    bvc thr_nv
    eor #$80
thr_nv:
    bmi lb_abstain

    lda best_idx
    clc
    adc #1
    sta lb_class
lb_ok_hook:
    lda #LB_STATUS_MLOK
    sta lb_status
    rts

lb_abstain:
    lda #0
    sta lb_class
    lda #LB_STATUS_ABST
    sta lb_status
    rts

build_lb_features:
    ; x0 = history_id < 4 ? history_id*2 - 3 : -3
    lda history_id
    cmp #4
    bcc x0_valid
    lda #$fd                    ; -3
    jmp store_x0
x0_valid:
    asl a
    sec
    sbc #3
store_x0:
    sta lb_feats+0

    ; x1 = event1 - 2
    lda event1
    sec
    sbc #2
    sta lb_feats+1

    ; x2 = choice2==1 -> -1, choice2==2 -> +1, else 0
    lda choice2
    cmp #CHOICE2_LENT
    bne x2_chk2
    lda #$ff
    jmp store_x2
x2_chk2:
    cmp #CHOICE2_KEPT
    bne x2_zero
    lda #1
    jmp store_x2
x2_zero:
    lda #0
store_x2:
    sta lb_feats+2

    ; x3 = promise_id==1 -> -1, promise_id==2 -> +1, else 0
    lda promise_id
    cmp #CHOICE1_FERRY
    bne x3_chk2
    lda #$ff
    jmp store_x3
x3_chk2:
    cmp #CHOICE1_SEEDS
    bne x3_zero
    lda #1
    jmp store_x3
x3_zero:
    lda #0
store_x3:
    sta lb_feats+3

    ; x4 = 1 (bias)
    lda #1
    sta lb_feats+4

    ; x5 = seed (0..7)
    lda seed
    sta lb_feats+5
    rts

; Input: A = class index (0, 1, or 2). Stores signed 16-bit score in lb_scores_lo/hi[class].
score_one_class:
    sta cur_class
    ; w_off = class * 6
    asl a                       ; *2
    sta tmp_arg
    asl a                       ; *4
    clc
    adc tmp_arg                 ; *6
    sta w_off

    lda #0
    sta acc_lo
    sta acc_hi
    sta feat_idx

score_loop:
    ldx feat_idx
    lda lb_feats,x
    sta mul_b
    ldy w_off
    lda lb_weights,y
    sta mul_a
    jsr mac_s8_s8
    inc w_off
    inc feat_idx
    lda feat_idx
    cmp #6
    bne score_loop

    ldx cur_class
    lda acc_lo
    sta lb_scores_lo,x
    lda acc_hi
    sta lb_scores_hi,x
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

    ; Unsigned 8x8 multiply (abs_a, abs_b in 0..127) -> prod_hi:prod_lo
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

; --- Canonical helpers & LW01 save/reopen ---

init_canonical_fields:
    lda #STAGE_ARRIVAL
    sta stage
    lda #1
    sta pos
    lda #0
    sta event1
    sta choice1
    sta choice2
    sta promise_id
    sta witness_mask
    sta villager_id
    sta delay
    sta retries
    sta ending_reached
    sta visits
    sta card_highlight
    sta active_sid_theme
    lda #4
    sta supply
    lda #HISTORY_NONE
    sta history_id
    rts

bump_revision:
    inc revision_lo
    bne rev_done
    inc revision_hi
rev_done:
    rts

clear_lookback:
    lda #0
    sta lb_step
    sta lb_status
    sta lb_class
    sta lb_scores_lo+0
    sta lb_scores_lo+1
    sta lb_scores_lo+2
    sta lb_scores_hi+0
    sta lb_scores_hi+1
    sta lb_scores_hi+2
    rts

copy_save_snapshot:
    ldx #15
save_cp:
    lda canon_state,x
    sta lw_save_data,x
    dex
    bpl save_cp
    rts

restore_save_snapshot:
    ldx #15
rest_cp:
    lda lw_save_data,x
    sta canon_state,x
    dex
    bpl rest_cp
    rts

; Update 8-byte LW_CARD_V1 and 16-bit canonical digest from canon_state[0..15].
update_card_and_digest:
    lda #1
    sta lw_card_v1+0
    lda choice1
    sta lw_card_v1+1
    lda choice2
    sta lw_card_v1+2
    lda witness_mask
    sta lw_card_v1+3
    lda promise_id
    sta lw_card_v1+4
    lda villager_id
    sta lw_card_v1+5
    lda revision_lo
    sta lw_card_v1+6
    lda revision_hi
    sta lw_card_v1+7

    lda #$5a
    sta dig_lo
    lda #$a5
    sta dig_hi
    ldx #0
dig_loop:
    lda canon_state,x
    eor dig_lo
    clc
    adc dig_hi
    sta dig_lo
    lda dig_hi
    asl a
    adc #0
    eor dig_lo
    sta dig_hi
    inx
    cpx #16
    bne dig_loop
    rts

; --- 3-voice PAL SID return theme writer ($D400..$D418) ---

play_sid_theme:
    ldx active_sid_theme
    ; 1. Gate OFF all 3 voices first to guarantee clean note re-trigger.
    lda sid_v1_ctrl_tbl,x
    and #$fe
    sta sid_v1_ctrl
    lda sid_v2_ctrl_tbl,x
    and #$fe
    sta sid_v2_ctrl
    lda sid_v3_ctrl_tbl,x
    and #$fe
    sta sid_v3_ctrl

    ; 2. ADSR envelopes for all 3 voices.
    lda #$09
    sta sid_v1_ad
    sta sid_v2_ad
    sta sid_v3_ad
    lda #$84
    sta sid_v1_sr
    sta sid_v2_sr
    sta sid_v3_sr

    ; 3. Voice 1, 2, 3 PAL frequencies.
    lda sid_v1_lo_tbl,x
    sta sid_v1_lo
    lda sid_v1_hi_tbl,x
    sta sid_v1_hi
    lda sid_v2_lo_tbl,x
    sta sid_v2_lo
    lda sid_v2_hi_tbl,x
    sta sid_v2_hi
    lda sid_v3_lo_tbl,x
    sta sid_v3_lo
    lda sid_v3_hi_tbl,x
    sta sid_v3_hi

    ; 4. Filter cutoff, routing, low-pass mode, and master volume.
    lda #$00
    sta sid_fc_lo
    lda sid_fc_hi_tbl,x
    sta sid_fc_hi
    lda sid_res_tbl,x
    sta sid_res_filt
    lda #$1f
    sta sid_mode_vol

    ; 5. Gate ON all 3 voices.
    lda sid_v1_ctrl_tbl,x
    sta sid_v1_ctrl
    lda sid_v2_ctrl_tbl,x
    sta sid_v2_ctrl
    lda sid_v3_ctrl_tbl,x
    sta sid_v3_ctrl
    rts

; --- VIC-II 40x25 screen & color redraw ---

redraw_all:
    jsr update_card_and_digest
    jsr draw_village_map
    jsr draw_stage_banner
    jsr draw_canon_row
    jsr draw_dialog_row
    jsr draw_mode_row
    jsr draw_card_row
    jsr redraw_card_color
    rts

; Determine active map index (0=arrival/crossing, 1..4=H0..H3).
get_map_index:
    lda stage
    cmp #STAGE_RETURN
    bcc map_idx_zero
    lda history_id
    cmp #4
    bcs map_idx_zero
    clc
    adc #1
    rts
map_idx_zero:
    lda #0
    rts

draw_village_map:
    jsr get_map_index
    sta cur_map
    tax
    lda map_border_tbl,x
    sta vic_border
    lda map_bg_tbl,x
    sta vic_bg

    ; Compute map string offset = cur_map * 32
    lda cur_map
    asl a
    asl a
    asl a
    asl a
    asl a
    sta str_off

    ; Color table offset = cur_map * 4
    lda cur_map
    asl a
    asl a
    sta col_off

    ; Blit 4 map rows (32 columns each) + per-row VIC-II colors.
    ldx #0
    ldy str_off
blit_m0:
    lda map_r0_tbl,y
    sta map_row0,x
    iny
    inx
    cpx #32
    bne blit_m0

    ldx #0
    ldy str_off
blit_m1:
    lda map_r1_tbl,y
    sta map_row1,x
    iny
    inx
    cpx #32
    bne blit_m1

    ldx #0
    ldy str_off
blit_m2:
    lda map_r2_tbl,y
    sta map_row2,x
    iny
    inx
    cpx #32
    bne blit_m2

    ldx #0
    ldy str_off
blit_m3:
    lda map_r3_tbl,y
    sta map_row3,x
    iny
    inx
    cpx #32
    bne blit_m3

    ; Fill map row colors
    ldy col_off
    lda map_col_tbl,y
    ldx #31
fill_c0:
    sta col_map0,x
    dex
    bpl fill_c0

    ldy col_off
    lda map_col_tbl+1,y
    ldx #31
fill_c1:
    sta col_map1,x
    dex
    bpl fill_c1

    ldy col_off
    lda map_col_tbl+2,y
    ldx #31
fill_c2:
    sta col_map2,x
    dex
    bpl fill_c2

    ldy col_off
    lda map_col_tbl+3,y
    ldx #31
fill_c3:
    sta col_map3,x
    dex
    bpl fill_c3

    ; Stamp walkable player marker '@' (screen code 0, bright white 1) on map_row2.
    lda pos
    asl a
    asl a
    clc
    adc #1
    tax
    lda #0
    sta map_row2,x
    lda #1
    sta col_map2,x
    rts

draw_stage_banner:
    lda stage
    asl a
    asl a
    asl a
    asl a
    asl a
    tay
    ldx #0
st_loop:
    lda stage_tbl,y
    sta stage_row,x
    iny
    inx
    cpx #32
    bne st_loop
    rts

draw_canon_row:
    ldx #31
cn_tmpl:
    lda canon_tmpl,x
    sta canon_row,x
    dex
    bpl cn_tmpl

    lda stage
    clc
    adc #$30
    sta canon_row+3

    lda history_id
    cmp #4
    bcc cn_hist_digit
    lda #45                     ; '-'
    jmp cn_store_h
cn_hist_digit:
    clc
    adc #$30
cn_store_h:
    sta canon_row+7

    lda event1
    clc
    adc #$30
    sta canon_row+11

    lda promise_id
    clc
    adc #$30
    sta canon_row+15

    lda supply
    clc
    adc #$30
    sta canon_row+19

    lda delay
    clc
    adc #$30
    sta canon_row+23

    lda retries
    clc
    adc #$30
    sta canon_row+27

    lda visits
    clc
    adc #$30
    sta canon_row+31
    rts

draw_dialog_row:
    lda stage
    cmp #STAGE_RETURN
    bcc draw_pre_dialog

    ; Check if model_on==1, lb_status==MLOK, and lb_class in 1..3.
    lda model_on
    beq draw_recomb_dialog
    lda lb_status
    cmp #LB_STATUS_MLOK
    bne draw_recomb_dialog
    lda lb_class
    beq draw_recomb_dialog
    cmp #4
    bcs draw_recomb_dialog

    ; Look-back line index = villager_id * 3 + (lb_class - 1)
    sec
    sbc #1
    sta tmp_arg
    lda villager_id
    beq lb_idx_ready
    lda tmp_arg
    clc
    adc #3
    sta tmp_arg
lb_idx_ready:
    lda tmp_arg
    asl a
    asl a
    asl a
    asl a
    asl a
    tay
    ldx #0
lb_dloop:
    lda lb_dialog_tbl,y
    sta dialog_row,x
    iny
    inx
    cpx #32
    bne lb_dloop
    rts

draw_pre_dialog:
    lda stage
    bne pre_not_arrival
    lda villager_id             ; 0=Kit, 1=Nell
    jmp pre_blit
pre_not_arrival:
    clc
    adc #1                      ; stage 1->2, 2->3, 3->4
pre_blit:
    asl a
    asl a
    asl a
    asl a
    asl a
    tay
    ldx #0
pre_loop:
    lda pre_dialog_tbl,y
    sta dialog_row,x
    iny
    inx
    cpx #32
    bne pre_loop
    rts

draw_recomb_dialog:
    ; Index = villager_id * 4 + (choice1 - 1) * 2 + (choice2 - 1)
    lda villager_id
    asl a
    asl a
    sta tmp_arg
    lda choice1
    sec
    sbc #1
    asl a
    clc
    adc tmp_arg
    sta tmp_arg
    lda choice2
    sec
    sbc #1
    clc
    adc tmp_arg
    asl a
    asl a
    asl a
    asl a
    asl a
    tay
    ldx #0
rec_loop:
    lda recomb_dialog_tbl,y
    sta dialog_row,x
    iny
    inx
    cpx #32
    bne rec_loop
    rts

draw_mode_row:
    ldx #31
md_tmpl:
    lda mode_tmpl,x
    sta mode_row,x
    dex
    bpl md_tmpl

    lda model_on
    clc
    adc #$30
    sta mode_row+3

    ; 4-char status tag at mode_row+8..+11
    lda lb_status
    asl a
    asl a
    tay
    ldx #0
tag_loop:
    lda lb_tag_tbl,y
    sta mode_row+8,x
    iny
    inx
    cpx #4
    bne tag_loop

    lda lb_step
    clc
    adc #$30
    sta mode_row+13

    lda lb_class
    clc
    adc #$30
    sta mode_row+19

    lda seed
    clc
    adc #$30
    sta mode_row+23

    lda active_sid_theme
    clc
    adc #$30
    sta mode_row+29
    rts

draw_card_row:
    ldx #31
cd_tmpl:
    lda card_tmpl,x
    sta card_row,x
    dex
    bpl cd_tmpl

    lda choice1
    clc
    adc #$30
    sta card_row+10

    lda choice2
    clc
    adc #$30
    sta card_row+14

    lda witness_mask
    clc
    adc #$30
    sta card_row+18

    lda villager_id
    bne cd_nell
    lda #11                     ; 'K' & $3f
    jmp cd_store_v
cd_nell:
    lda #14                     ; 'N' & $3f
cd_store_v:
    sta card_row+22

    ; Format dig_hi:dig_lo as 4 uppercase hex screen codes at card_row+28..+31.
    lda dig_hi
    lsr a
    lsr a
    lsr a
    lsr a
    tax
    lda hex_sc_tbl,x
    sta card_row+28

    lda dig_hi
    and #$0f
    tax
    lda hex_sc_tbl,x
    sta card_row+29

    lda dig_lo
    lsr a
    lsr a
    lsr a
    lsr a
    tax
    lda hex_sc_tbl,x
    sta card_row+30

    lda dig_lo
    and #$0f
    tax
    lda hex_sc_tbl,x
    sta card_row+31
    rts

redraw_card_color:
    lda card_highlight
    beq cc_dim
    lda #7                      ; Yellow highlight when card inspector toggled
    jmp cc_fill
cc_dim:
    lda #15                     ; Light grey default
cc_fill:
    ldx #hud_width-1
cc_loop:
    sta col_card,x
    dex
    bpl cc_loop
    rts

; --- Read-only tables ---

hex_sc_tbl:
    sc_str "0123456789ABCDEF"

canon_tmpl:
    sc_str "ST:0 H:- E:0 P:0 S:4 D:0 R:0 V:0"
mode_tmpl:
    sc_str "ML:0 LB:AUTH 0/3 C:0 T:0 SID:0  "
card_tmpl:
    sc_str "CARD V1 G:0 L:0 W:0 V:K DIG:0000"

lb_tag_tbl:
    sc_str "AUTHSTEPMLOKLATEABSTCANC"

map_border_tbl:
    .byte 6, 14, 6, 5, 11
map_bg_tbl:
    .byte 0, 6, 0, 0, 0
map_col_tbl:
    .byte 15, 14, 12, 6
    .byte 7, 1, 3, 14
    .byte 3, 15, 11, 14
    .byte 13, 7, 5, 3
    .byte 5, 15, 12, 6

; 3-voice PAL SID arrangements (0=Arrival, 1..4=Return H0..H3).
sid_v1_lo_tbl:   .byte $88, $9d, $3b, $d9, $ed
sid_v1_hi_tbl:   .byte $13, $18, $17, $20, $15
sid_v1_ctrl_tbl: .byte $11, $11, $11, $11, $11
sid_v2_lo_tbl:   .byte $a2, $88, $6b, $12, $6b
sid_v2_hi_tbl:   .byte $0e, $13, $11, $1a, $11
sid_v2_ctrl_tbl: .byte $11, $11, $11, $11, $11
sid_v3_lo_tbl:   .byte $e2, $c4, $c4, $84, $51
sid_v3_hi_tbl:   .byte $04, $09, $09, $06, $07
sid_v3_ctrl_tbl: .byte $11, $21, $11, $21, $21
sid_fc_hi_tbl:   .byte $30, $90, $54, $a8, $44
sid_res_tbl:     .byte $07, $27, $17, $37, $47

; Signed 8-bit integer weights for 3 look-back classes x 6 features.
lb_weights:
    .byte $fd, $fc, $fe, $fd, $06, $00  ; [-3, -4, -2, -3, 6, 0]
    .byte $03, $04, $ff, $03, $06, $00  ; [ 3,  4, -1,  3, 6, 0]
    .byte $00, $01, $06, $00, $07, $01  ; [ 0,  1,  6,  0, 7, 1]

; Village map rows (5 maps x 32 bytes per row table, each <= 160 bytes).
map_r0_tbl:
    sc_str "DOCK:KIT    [GATE]    BEDS:NELL "
    sc_str "DOCK:3HOME* [OPEN]    BEDS:WET  "
    sc_str "DOCK:3HOME  [OPEN]    BEDS:DARK*"
    sc_str "DOCK:HELD*  [SHUT]    BEDS:DRY  "
    sc_str "DOCK:LONG   [SHUT]    BEDS:DRY* "

map_r1_tbl:
    sc_str "=== [SKIFF]  !##!   ... ========"
    sc_str "=== [HOME*]  /==/   ::: ....::::"
    sc_str "=== [HOME ]  /==/   ::: ....:::*"
    sc_str "=== [WAIT*]  !XX!   ... ####### "
    sc_str "=== [WAIT ]  !XX!   ... #######*"

map_r2_tbl:
    sc_str "---.---.---.----.---.---.---.---"
    sc_str "---.---.---.====.:::.:::.---.---"
    sc_str "---.---.---.====.:::.:::.---.---"
    sc_str ":::.:::.---.----.---.---.---.---"
    sc_str ":::.:::.---.----.---.---.---.---"

map_r3_tbl:
    sc_str "........... TIDE LOW ..........."
    sc_str "==== BAY CLEAR * LAMP AT DOCK =="
    sc_str "==== BAY CLEAR   LAMP AT BEDS =="
    sc_str ":::: BEDS DRY  * LAMP AT DOCK ::"
    sc_str ":::: BEDS DRY    LAMP AT BEDS ::"

stage_tbl:
    sc_str "VILLAGE: WALK OR G FOR CROSSING "
    sc_str "VERBS: B:BRACE R:RELAY A:ANCHOR "
    sc_str "GATE CHOICE: 1:FERRY  2:SEEDS   "
    sc_str "LAMP CHOICE: 1:LEND(-2) 2:KEEP  "
    sc_str "RETURN: E:END S:SAVE L:LB X:CANC"
    sc_str "ENDING COMMITTED  S:SAVE  N:NEW "

pre_dialog_tbl:
    sc_str "KIT: THREE KIDS ACROSS THE BAY. "
    sc_str "NELL: KEEP TIDE OUT OF MY BEDS. "
    sc_str "CROSSING: BRACE RELAY OR ANCHOR "
    sc_str "IVO: ONE GATE. 1 FERRY  2 SEEDS "
    sc_str "IVO: ONE LAMP. 1 LEND   2 KEEP  "

recomb_dialog_tbl:
    sc_str "KIT: THREE HOME. LAMP HELPED.   "
    sc_str "KIT: THREE HOME IN THE DARK.    "
    sc_str "KIT: FERRY HELD WITH YOUR LAMP. "
    sc_str "KIT: LONG ROW WITHOUT A LAMP.   "
    sc_str "NELL: HALF A ROW BY LAMP LIGHT. "
    sc_str "NELL: HALF A ROW IN THE DARK.   "
    sc_str "NELL: BEDS DRY. LAMP SHARED.    "
    sc_str "NELL: BEDS DRY. FERRY WAITED.   "

lb_dialog_tbl:
    sc_str "KIT(LB): BRACED BOATS ARE HOME. "
    sc_str "KIT(LB): ANCHORED BY THE PIER.  "
    sc_str "KIT(LB): RELAY HELD THE CHANNEL."
    sc_str "NELL(LB): BRACED GATE HELD LINE."
    sc_str "NELL(LB): ANCHORED ROWS STAYED. "
    sc_str "NELL(LB): RELAY BROUGHT US TIME."

; --- Canonical 16-byte state block (owned 100% by 6510 game rules) ---

canon_state:
stage:          .byte 0
pos:            .byte 1
event1:         .byte 0
choice1:        .byte 0
choice2:        .byte 0
history_id:     .byte $ff
promise_id:     .byte 0
witness_mask:   .byte 0
villager_id:    .byte 0
supply:         .byte 4
delay:          .byte 0
retries:        .byte 0
ending_reached: .byte 0
visits:         .byte 0
revision_lo:    .byte 1
revision_hi:    .byte 0

; --- LW01 save checkpoint (20 bytes: magic + 16-byte canonical copy) ---

lw_save_magic:  .byte "LW01"
lw_save_data:   .res 16

; --- LW_CARD_V1 versioned 8-byte state card + 16-bit canonical digest ---

lw_card_v1:     .res 8
dig_lo:         .byte 0
dig_hi:         .byte 0

; --- Ephemeral look-back state (never saved, never alters canon_state) ---

model_on:       .byte 0
seed:           .byte 0
lb_step:        .byte 0
lb_status:      .byte 0
lb_class:       .byte 0
lb_scores_lo:   .res 3
lb_scores_hi:   .res 3
lb_feats:       .res 6

; --- UI & math scratch (zero zero-page usage) ---

card_highlight:   .byte 0
active_sid_theme: .byte 0
prev_joy:         .byte 0
cur_joy:          .byte 0
joy_edge:         .byte 0
tmp_arg:          .byte 0
cur_map:          .byte 0
str_off:          .byte 0
col_off:          .byte 0
cur_class:        .byte 0
w_off:            .byte 0
feat_idx:         .byte 0
mul_a:            .byte 0
mul_b:            .byte 0
mul_sign:         .byte 0
abs_a:            .byte 0
abs_b:            .byte 0
prod_lo:          .byte 0
prod_hi:          .byte 0
acc_lo:           .byte 0
acc_hi:           .byte 0
best_idx:         .byte 0
best_lo:          .byte 0
best_hi:          .byte 0
