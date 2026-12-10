// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::FormatError;

/// Stub until the UE4 `Input.ini` format lands.
#[derive(Debug, Clone)]
pub struct UeIni;

impl UeIni {
    pub fn parse(_text: String) -> Result<UeIni, FormatError> {
        Err(FormatError::InvalidValue("ue4_ini not ready".into()))
    }
}
