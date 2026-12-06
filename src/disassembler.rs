#![allow(dead_code)]

#[allow(clippy::upper_case_acronyms)] // Opcode names are the Intel 8080 mnemonics.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Opcode {
    NOP,
    LXI,
    STAX,
    INX,
    INR,
    DCR,
    MVI,
    DAD,
    LDAX,
    DCX,
    RLC,
    RRC,
    RAL,
    RAR,
    SHLD,
    DAA,
    LHLD,
    CMA,
    STA,
    STC,
    LDA,
    CMC,
    MOV,
    HLT,
    ADD,
    ADC,
    SUB,
    SBB,
    ANA,
    XRA,
    ORA,
    CMP,
    RCC,
    POP,
    JCC,
    JMP,
    CCC,
    PUSH,
    ADI,
    ACI,
    SUI,
    SBI,
    ANI,
    XRI,
    ORI,
    CPI,
    RST,
    RET,
    CALL,
    OUT,
    IN,
    XTHL,
    PCHL,
    XCHG,
    DI,
    SPHL,
    EI,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Reg {
    B,
    C,
    D,
    E,
    H,
    L,
    M,
    A,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum RegPair {
    BC,
    DE,
    HL,
    SP,
}

fn bump(bytes: &[u8], i: &mut usize) -> u8 {
    *i += 1;
    assert!(
        *i < bytes.len(),
        "operand byte at {} out of bounds (stream length {})",
        *i,
        bytes.len()
    );
    bytes[*i]
}

fn disassemble(bytes: &[u8]) {
    let mut i: usize = 0;

    while i < bytes.len() {
        let (opcode, operands) = disassemble_op(bytes[i]);
        match operands {
            0 => {
                println!("{:?}", opcode);
            }
            1 => {
                let byte1 = bump(bytes, &mut i);
                println!("{:?}\n{:02X}", opcode, byte1);
            }
            2 => {
                let byte1 = bump(bytes, &mut i);
                let byte2 = bump(bytes, &mut i);
                println!("{:?}\n{:02X} {:02X}", opcode, byte1, byte2);
            }
            _ => unreachable!("invalid opcode"),
        }
        i += 1; // advance past the opcode byte itself, for every arm
    }
}

pub fn disassemble_rp(byte: u8) -> RegPair {
    let pair = (byte >> 4) & 0x03;
    match pair {
        0x00 => RegPair::BC,
        0x01 => RegPair::DE,
        0x02 => RegPair::HL,
        0x03 => RegPair::SP,
        _ => unreachable!("invalid register pair"),
    }
}

fn disassemble_reg(reg: u8) -> Reg {
    match reg {
        0x00 => Reg::B,
        0x01 => Reg::C,
        0x02 => Reg::D,
        0x03 => Reg::E,
        0x04 => Reg::H,
        0x05 => Reg::L,
        0x06 => Reg::M,
        0x07 => Reg::A,
        _ => unreachable!("invalid register"),
    }
}

pub fn disassemble_ddd(byte: u8) -> Reg {
    disassemble_reg((byte >> 3) & 0x7)
}

pub fn disassemble_sss(byte: u8) -> Reg {
    disassemble_reg(byte & 0x7)
}

pub fn disassemble_op(byte: u8) -> (Opcode, u8) {
    match byte {
        // Undocumented 8080 opcodes below use their commonly accepted aliases.
        0x00 => (Opcode::NOP, 0),
        0x01 => (Opcode::LXI, 2),
        0x02 => (Opcode::STAX, 0),
        0x03 => (Opcode::INX, 0),
        0x04 => (Opcode::INR, 0),
        0x05 => (Opcode::DCR, 0),
        0x06 => (Opcode::MVI, 1),
        0x07 => (Opcode::RLC, 0),
        0x08 => (Opcode::NOP, 0), // undocumented
        0x09 => (Opcode::DAD, 0),
        0x0A => (Opcode::LDAX, 0),
        0x0B => (Opcode::DCX, 0),
        0x0C => (Opcode::INR, 0),
        0x0D => (Opcode::DCR, 0),
        0x0E => (Opcode::MVI, 1),
        0x0F => (Opcode::RRC, 0),

        0x10 => (Opcode::NOP, 0), // undocumented
        0x11 => (Opcode::LXI, 2),
        0x12 => (Opcode::STAX, 0),
        0x13 => (Opcode::INX, 0),
        0x14 => (Opcode::INR, 0),
        0x15 => (Opcode::DCR, 0),
        0x16 => (Opcode::MVI, 1),
        0x17 => (Opcode::RAL, 0),
        0x18 => (Opcode::NOP, 0), // undocumented
        0x19 => (Opcode::DAD, 0),
        0x1A => (Opcode::LDAX, 0),
        0x1B => (Opcode::DCX, 0),
        0x1C => (Opcode::INR, 0),
        0x1D => (Opcode::DCR, 0),
        0x1E => (Opcode::MVI, 1),
        0x1F => (Opcode::RAR, 0),

        0x20 => (Opcode::NOP, 0), // undocumented
        0x21 => (Opcode::LXI, 2),
        0x22 => (Opcode::SHLD, 2),
        0x23 => (Opcode::INX, 0),
        0x24 => (Opcode::INR, 0),
        0x25 => (Opcode::DCR, 0),
        0x26 => (Opcode::MVI, 1),
        0x27 => (Opcode::DAA, 0),
        0x28 => (Opcode::NOP, 0), // undocumented
        0x29 => (Opcode::DAD, 0),
        0x2A => (Opcode::LHLD, 2),
        0x2B => (Opcode::DCX, 0),
        0x2C => (Opcode::INR, 0),
        0x2D => (Opcode::DCR, 0),
        0x2E => (Opcode::MVI, 1),
        0x2F => (Opcode::CMA, 0),

        0x30 => (Opcode::NOP, 0), // undocumented
        0x31 => (Opcode::LXI, 2),
        0x32 => (Opcode::STA, 2),
        0x33 => (Opcode::INX, 0),
        0x34 => (Opcode::INR, 0),
        0x35 => (Opcode::DCR, 0),
        0x36 => (Opcode::MVI, 1),
        0x37 => (Opcode::STC, 0),
        0x38 => (Opcode::NOP, 0), // undocumented
        0x39 => (Opcode::DAD, 0),
        0x3A => (Opcode::LDA, 2),
        0x3B => (Opcode::DCX, 0),
        0x3C => (Opcode::INR, 0),
        0x3D => (Opcode::DCR, 0),
        0x3E => (Opcode::MVI, 1),
        0x3F => (Opcode::CMC, 0),

        0x76 => (Opcode::HLT, 0),
        0x40..=0x7F => (Opcode::MOV, 0),
        0x80..=0x87 => (Opcode::ADD, 0),
        0x88..=0x8F => (Opcode::ADC, 0),
        0x90..=0x97 => (Opcode::SUB, 0),
        0x98..=0x9F => (Opcode::SBB, 0),
        0xA0..=0xA7 => (Opcode::ANA, 0),
        0xA8..=0xAF => (Opcode::XRA, 0),
        0xB0..=0xB7 => (Opcode::ORA, 0),
        0xB8..=0xBF => (Opcode::CMP, 0),

        0xC0 => (Opcode::RCC, 0),
        0xC1 => (Opcode::POP, 0),
        0xC2 => (Opcode::JCC, 2),
        0xC3 => (Opcode::JMP, 2),
        0xC4 => (Opcode::CCC, 2),
        0xC5 => (Opcode::PUSH, 0),
        0xC6 => (Opcode::ADI, 1),
        0xC7 => (Opcode::RST, 0),
        0xC8 => (Opcode::RCC, 0),
        0xC9 => (Opcode::RET, 0),
        0xCA => (Opcode::JCC, 2),
        0xCB => (Opcode::JMP, 2), // undocumented
        0xCC => (Opcode::CCC, 2),
        0xCD => (Opcode::CALL, 2),
        0xCE => (Opcode::ACI, 1),
        0xCF => (Opcode::RST, 0),

        0xD0 => (Opcode::RCC, 0),
        0xD1 => (Opcode::POP, 0),
        0xD2 => (Opcode::JCC, 2),
        0xD3 => (Opcode::OUT, 1),
        0xD4 => (Opcode::CCC, 2),
        0xD5 => (Opcode::PUSH, 0),
        0xD6 => (Opcode::SUI, 1),
        0xD7 => (Opcode::RST, 0),
        0xD8 => (Opcode::RCC, 0),
        0xD9 => (Opcode::RET, 0), // undocumented
        0xDA => (Opcode::JCC, 2),
        0xDB => (Opcode::IN, 1),
        0xDC => (Opcode::CCC, 2),
        0xDD => (Opcode::CALL, 2), // undocumented
        0xDE => (Opcode::SBI, 1),
        0xDF => (Opcode::RST, 0),

        0xE0 => (Opcode::RCC, 0),
        0xE1 => (Opcode::POP, 0),
        0xE2 => (Opcode::JCC, 2),
        0xE3 => (Opcode::XTHL, 0),
        0xE4 => (Opcode::CCC, 2),
        0xE5 => (Opcode::PUSH, 0),
        0xE6 => (Opcode::ANI, 1),
        0xE7 => (Opcode::RST, 0),
        0xE8 => (Opcode::RCC, 0),
        0xE9 => (Opcode::PCHL, 0),
        0xEA => (Opcode::JCC, 2),
        0xEB => (Opcode::XCHG, 0),
        0xEC => (Opcode::CCC, 2),
        0xED => (Opcode::CALL, 2), // undocumented
        0xEE => (Opcode::XRI, 1),
        0xEF => (Opcode::RST, 0),

        0xF0 => (Opcode::RCC, 0),
        0xF1 => (Opcode::POP, 0),
        0xF2 => (Opcode::JCC, 2),
        0xF3 => (Opcode::DI, 0),
        0xF4 => (Opcode::CCC, 2),
        0xF5 => (Opcode::PUSH, 0),
        0xF6 => (Opcode::ORI, 1),
        0xF7 => (Opcode::RST, 0),
        0xF8 => (Opcode::RCC, 0),
        0xF9 => (Opcode::SPHL, 0),
        0xFA => (Opcode::JCC, 2),
        0xFB => (Opcode::EI, 0),
        0xFC => (Opcode::CCC, 2),
        0xFD => (Opcode::CALL, 2), // undocumented
        0xFE => (Opcode::CPI, 1),
        0xFF => (Opcode::RST, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hlt_wins_over_mov_range() {
        assert_eq!(disassemble_op(0x75), (Opcode::MOV, 0));
        assert_eq!(disassemble_op(0x76), (Opcode::HLT, 0));
        assert_eq!(disassemble_op(0x77), (Opcode::MOV, 0));
    }

    #[test]
    fn operand_byte_counts() {
        let cases = [
            // 0 operand bytes
            (0x00, Opcode::NOP, 0),
            (0x2F, Opcode::CMA, 0),
            (0x37, Opcode::STC, 0),
            (0x3F, Opcode::CMC, 0),
            (0xC9, Opcode::RET, 0),
            (0x41, Opcode::MOV, 0),
            (0xC7, Opcode::RST, 0),
            // 1 operand byte
            (0x06, Opcode::MVI, 1),
            (0xC6, Opcode::ADI, 1),
            (0xD3, Opcode::OUT, 1),
            (0xDB, Opcode::IN, 1),
            // 2 operand bytes
            (0x01, Opcode::LXI, 2),
            (0xC3, Opcode::JMP, 2),
            (0xC2, Opcode::JCC, 2),
            (0xCD, Opcode::CALL, 2),
            (0x22, Opcode::SHLD, 2),
            (0x2A, Opcode::LHLD, 2),
            (0x32, Opcode::STA, 2),
            (0x3A, Opcode::LDA, 2),
        ];

        for (byte, opcode, operand_len) in cases {
            assert_eq!(disassemble_op(byte), (opcode, operand_len));
        }
    }

    #[test]
    fn alu_range_boundaries() {
        assert_eq!(disassemble_op(0x87), (Opcode::ADD, 0));
        assert_eq!(disassemble_op(0x88), (Opcode::ADC, 0));
        assert_eq!(disassemble_op(0xBF), (Opcode::CMP, 0));
    }

    #[test]
    fn mov_register_fields_decode_destination_and_source() {
        assert_eq!(disassemble_ddd(0x41), Reg::B);
        assert_eq!(disassemble_sss(0x41), Reg::C);
        assert_eq!(disassemble_ddd(0x7E), Reg::A);
        assert_eq!(disassemble_sss(0x7E), Reg::M);
    }

    #[test]
    fn undocumented_opcodes_alias_documented() {
        assert_eq!(disassemble_op(0x08), (Opcode::NOP, 0));
        assert_eq!(disassemble_op(0xCB), (Opcode::JMP, 2));
        assert_eq!(disassemble_op(0xD9), (Opcode::RET, 0));
        assert_eq!(disassemble_op(0xDD), (Opcode::CALL, 2));
    }
}
