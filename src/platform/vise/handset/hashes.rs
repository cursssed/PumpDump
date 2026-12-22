// Native hashes and signatures are in VISE profiles/natives.1.0.2.1.json and
// scripts/lib/ui_kit_draw.luau. VISE dispatches them on the registered script tick.
pub(super) const PLAYER_PED: u64 = 0x6471F11FF69D8A77;
pub(super) const PHONE_MODEL: u64 = 0xC9C4698B309482AE;
pub(super) const RIGHT_HAND: u64 = 0x562E4C2A72A20A2F;
pub(super) const LEFT_HAND: u64 = 0xECDA45FE2912BC38;
pub(super) const ENTITY_MODEL: u64 = 0x6DEF2C9A2589560C;
pub(super) const ENTITY_EXISTS: u64 = 0xD1F0E9882BD42914;
pub(super) const GET_TARGET: u64 = 0x05DB53CE80F94EE6;
pub(super) const SET_TARGET: u64 = 0x8322B5196D98C143;
pub(super) const ALLOCATE_TARGET: u64 = 0x1C97BB4B57671734;
pub(super) const DEALLOCATE_TARGET: u64 = 0xB349B42239365CDF;
pub(super) const DEFAULT_DRAW_TARGET: u64 = 0x92C93F43E72CA7D7;
pub(super) const SET_DRAW_TARGET: u64 = 0xD72A98A81AAF321E;
pub(super) const DRAW_SPRITE: u64 = 0x9F47B86CD5A28148;
pub(super) const FRAME_COUNT: u64 = 0x030EFF3E882056A7;
pub(super) const DISABLE_CONTROL: u64 = 0xF863094301664992;

// VISE scripts/lib/ui_kit_game.luau READ families: game menu, script pad, frontend.
// Keep in sync with vise::KEYS. Sample before disabling the phone controls.
pub(super) const CONTROL_PRESSED: u64 = 0x6A8DA5B50C5DE432;
pub(super) const PHONE_CONTROLS: [[u64; 3]; 9] = [
    [0xAD7FCC5B, 0x1AF81D9E, 0xA65EBAB4], // left
    [0x65F9EC5B, 0x82A9B758, 0xDEB34313], // right
    [0x911CB09E, 0x0DC15ADD, 0x6319DB71], // up
    [0x4403F97F, 0xB1DA5574, 0x05CA7C52], // down
    [0x43DBF61F, 0x37933367, 0xC7B5340A], // select
    [0x308588E6, 0x22A3B800, 0x156F7119], // back
    [0x110AD1D2, 0x91E9231C, 0x17BEC168], // next tab (RB)
    [0xCBD5B26E, 0xE624C062, 0xE885EF16], // previous tab (LB)
    [0xD596CFB0, 0x771D6E13, 0x7C0162C0], // Y / Triangle
];
pub(super) const EXTRA_BLOCKED: &[u64] = &[0x4CF871D0];
