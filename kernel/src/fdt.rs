fn word(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_be_bytes(
        bytes.get(offset..offset.checked_add(4)?)?.try_into().ok()?,
    ))
}

fn section(bytes: &[u8], start_word: usize, size_word: usize) -> Option<&[u8]> {
    let start = word(bytes, start_word)? as usize;
    let size = word(bytes, size_word)? as usize;
    bytes.get(start..start.checked_add(size)?)
}

pub fn pl011_base(reserved: &[u8]) -> Option<usize> {
    if word(reserved, 0)? != 0xd00d_feed {
        return None;
    }
    let blob = reserved.get(..word(reserved, 4)? as usize)?;
    let structure = section(blob, 8, 36)?;
    let strings = section(blob, 12, 32)?;
    let mut offset = 0;
    let mut depth = 0usize;
    let mut address_cells = 0;
    let mut size_cells = 0;
    let mut pl011 = false;
    let mut registers = None;

    // shortcut: QEMU virt exposes PL011 directly under the root, add bus translation for other boards.
    loop {
        let token = word(structure, offset)?;
        offset += 4;
        match token {
            1 => {
                let name = structure
                    .get(offset..)?
                    .iter()
                    .position(|&byte| byte == 0)?;
                offset = (offset + name + 1).next_multiple_of(4);
                depth += 1;
                if depth == 2 {
                    pl011 = false;
                    registers = None;
                }
            }
            2 => {
                if depth == 2 && pl011 && address_cells == 2 && size_cells == 2 {
                    let reg: &[u8; 16] = registers?;
                    let base =
                        usize::try_from(u64::from_be_bytes(reg[..8].try_into().ok()?)).ok()?;
                    let size = u64::from_be_bytes(reg[8..].try_into().ok()?);
                    if base.is_multiple_of(4) && base.checked_add(0x18).is_some() && size >= 0x1c {
                        return Some(base);
                    }
                }
                depth = depth.checked_sub(1)?;
            }
            3 => {
                let size = word(structure, offset)? as usize;
                let name_offset = word(structure, offset + 4)? as usize;
                let name = strings
                    .get(name_offset..)?
                    .split(|&byte| byte == 0)
                    .next()?;
                offset += 8;
                let end = offset.checked_add(size)?;
                let data = structure.get(offset..end)?;
                offset = end.next_multiple_of(4);
                match (depth, name) {
                    (1, b"#address-cells") => address_cells = word(data, 0)?,
                    (1, b"#size-cells") => size_cells = word(data, 0)?,
                    (2, b"compatible") => {
                        pl011 = data
                            .split(|&byte| byte == 0)
                            .any(|entry| entry == b"arm,pl011")
                    }
                    (2, b"reg") => registers = data.get(..16).and_then(|reg| reg.try_into().ok()),
                    _ => {}
                }
            }
            4 => {}
            _ => return None,
        }
    }
}
