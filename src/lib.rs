//! # Leitor MIFARE
//!
//! Biblioteca para leitura de cartões RFID MIFARE usando leitores PC/SC.
//!
//! Esta crate fornece funcionalidades para detectar e ler o UID (Unique Identifier)
//! de cartões MIFARE através de leitores compatíveis com o padrão PC/SC, como o ACR122U.
//!
//! # Exemplos
//!
//! ```no_run
//! use leitor_mifare::{RfidReader, ReaderError};
//!
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let mut reader = RfidReader::new()?;
//!
//!     if let Some(uid) = reader.wait_for_card()? {
//!         println!("UID detectado: {}", reader.format_uid(&uid));
//!     }
//!
//!     Ok(())
//! }
//! ```

use pcsc::*;
use std::ffi::CString;
use std::fmt;
use std::time::Duration;
use thiserror::Error;

/// Erros específicos do leitor RFID.
#[derive(Error, Debug)]
pub enum ReaderError {
    /// Erro de comunicação PC/SC.
    #[error("Erro PC/SC: {0}")]
    PcscError(#[from] pcsc::Error),

    /// Nenhum leitor foi encontrado no sistema.
    #[error("Nenhum leitor PC/SC encontrado")]
    NoReaderFound,

    /// Status Word inesperado retornado pelo cartão.
    #[error("Status Word inesperado: {sw1:02X} {sw2:02X}")]
    UnexpectedStatusWord { sw1: u8, sw2: u8 },

    /// Resposta inválida do cartão.
    #[error("Resposta inválida do cartão")]
    InvalidResponse,
}

/// Tipo de resultado para operações do leitor RFID.
pub type Result<T> = std::result::Result<T, ReaderError>;

/// Representação de um UID de cartão RFID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardUid(Vec<u8>);

impl CardUid {
    /// Cria um novo UID a partir de um vetor de bytes.
    #[must_use]
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// Retorna o UID como uma slice de bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// Formata o UID como uma string hexadecimal separada por dois pontos.
    ///
    /// # Exemplos
    ///
    /// ```
    /// use leitor_mifare::CardUid;
    ///
    /// let uid = CardUid::new(vec![0x04, 0xA3, 0xB2, 0xC1]);
    /// assert_eq!(uid.format_hex(), "04:A3:B2:C1");
    /// ```
    #[must_use]
    pub fn format_hex(&self) -> String {
        self.0
            .iter()
            .map(|byte| format!("{byte:02X}"))
            .collect::<Vec<_>>()
            .join(":")
    }

    /// Converte o UID para um número inteiro decimal.
    ///
    /// Os bytes são interpretados em big-endian (byte mais significativo primeiro).
    ///
    /// # Exemplos
    ///
    /// ```
    /// use leitor_mifare::CardUid;
    ///
    /// let uid = CardUid::new(vec![0x01, 0x02, 0x03, 0x04]);
    /// assert_eq!(uid.to_decimal(), 16909060);
    /// ```
    #[must_use]
    pub fn to_decimal(&self) -> u64 {
        self.0
            .iter()
            .fold(0u64, |acc, &byte| (acc << 8) | u64::from(byte))
    }
}

impl fmt::Display for CardUid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.format_hex())
    }
}

/// Leitor RFID principal que gerencia a comunicação com cartões MIFARE.
pub struct RfidReader {
    context: Context,
    reader_name: CString,
}

impl RfidReader {
    /// Cria uma nova instância do leitor RFID.
    ///
    /// # Erros
    ///
    /// Retorna erro se não conseguir estabelecer contexto PC/SC ou se não encontrar nenhum leitor.
    ///
    /// # Exemplos
    ///
    /// ```no_run
    /// use leitor_mifare::RfidReader;
    ///
    /// let reader = RfidReader::new()?;
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn new() -> Result<Self> {
        let context = Context::establish(Scope::System)?;
        let reader_name = Self::find_first_reader(&context)?;

        Ok(Self {
            context,
            reader_name,
        })
    }

    /// Retorna o nome do leitor em uso.
    #[must_use]
    pub fn reader_name(&self) -> &str {
        self.reader_name.to_str().unwrap_or("Unknown")
    }

    /// Aguarda a presença de um cartão e retorna seu UID.
    ///
    /// Esta função bloqueia até que um cartão seja detectado.
    ///
    /// # Erros
    ///
    /// Retorna erro se houver falha na comunicação com o leitor ou cartão.
    pub fn wait_for_card(&self) -> Result<Option<CardUid>> {
        loop {
            match self.check_card_presence()? {
                CardStatus::Present => {
                    if let Some(uid) = self.try_read_uid()? {
                        return Ok(Some(uid));
                    }
                }
                CardStatus::Absent => {
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        }
    }

    /// Verifica se um cartão está presente no leitor.
    ///
    /// # Erros
    ///
    /// Retorna erro se houver falha na comunicação com o leitor.
    pub fn check_card_presence(&self) -> Result<CardStatus> {
        let mut reader_states = vec![ReaderState::new(self.reader_name.clone(), State::UNAWARE)];

        match self
            .context
            .get_status_change(Duration::from_millis(500), &mut reader_states)
        {
            Ok(()) => {
                let state = reader_states[0].event_state();
                if state.contains(State::PRESENT) && !state.contains(State::EMPTY) {
                    Ok(CardStatus::Present)
                } else {
                    Ok(CardStatus::Absent)
                }
            }
            Err(pcsc::Error::Timeout) => Ok(CardStatus::Absent),
            Err(e) => Err(e.into()),
        }
    }

    /// Aguarda a remoção do cartão do leitor.
    ///
    /// Esta função bloqueia até que o cartão seja removido.
    ///
    /// # Erros
    ///
    /// Retorna erro se houver falha na comunicação com o leitor.
    pub fn wait_for_card_removal(&self) -> Result<()> {
        loop {
            let mut reader_states =
                vec![ReaderState::new(self.reader_name.clone(), State::UNAWARE)];

            self.context
                .get_status_change(Duration::from_millis(100), &mut reader_states)?;

            let state = reader_states[0].event_state();
            if state.contains(State::EMPTY) {
                return Ok(());
            }

            std::thread::sleep(Duration::from_millis(200));
        }
    }

    /// Formata um UID como string hexadecimal.
    ///
    /// # Exemplos
    ///
    /// ```
    /// use leitor_mifare::{RfidReader, CardUid};
    ///
    /// let uid = CardUid::new(vec![0x04, 0xA3, 0xB2, 0xC1]);
    /// # let reader = || -> Result<String, Box<dyn std::error::Error>> {
    /// #     Ok(uid.format_hex())
    /// # };
    /// # let formatted = reader().unwrap();
    /// # assert_eq!(formatted, "04:A3:B2:C1");
    /// ```
    #[must_use]
    pub fn format_uid(&self, uid: &CardUid) -> String {
        uid.format_hex()
    }

    /// Encontra o primeiro leitor disponível no sistema.
    fn find_first_reader(context: &Context) -> Result<CString> {
        let mut readers_buf = [0u8; 2048];
        let readers = context.list_readers(&mut readers_buf)?;

        readers
            .into_iter()
            .next()
            .map(|name| name.to_owned())
            .ok_or(ReaderError::NoReaderFound)
    }

    /// Tenta conectar ao cartão e ler seu UID.
    fn try_read_uid(&self) -> Result<Option<CardUid>> {
        match self.context.connect(
            &self.reader_name,
            ShareMode::Shared,
            Protocols::T0 | Protocols::T1,
        ) {
            Ok(card) => self.read_uid_from_card(&card).map(Some),
            Err(pcsc::Error::RemovedCard | pcsc::Error::NoSmartcard) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// Lê o UID do cartão conectado usando comando APDU.
    fn read_uid_from_card(&self, card: &Card) -> Result<CardUid> {
        const GET_UID_APDU: [u8; 5] = [0xFF, 0xCA, 0x00, 0x00, 0x00];

        let mut recv_buffer = [0u8; MAX_BUFFER_SIZE];
        let response = card.transmit(&GET_UID_APDU, &mut recv_buffer)?;

        Self::parse_uid_response(response)
    }

    /// Analisa a resposta APDU e extrai o UID.
    fn parse_uid_response(response: &[u8]) -> Result<CardUid> {
        if response.len() < 2 {
            return Err(ReaderError::InvalidResponse);
        }

        let sw1 = response[response.len() - 2];
        let sw2 = response[response.len() - 1];

        if sw1 == 0x90 && sw2 == 0x00 {
            let uid_data = &response[..response.len() - 2];
            Ok(CardUid::new(uid_data.to_vec()))
        } else {
            Err(ReaderError::UnexpectedStatusWord { sw1, sw2 })
        }
    }
}

/// Status de presença de um cartão no leitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardStatus {
    /// Cartão está presente no leitor.
    Present,
    /// Nenhum cartão presente no leitor.
    Absent,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_card_uid_new() {
        let bytes = vec![0x04, 0xA3, 0xB2, 0xC1];
        let uid = CardUid::new(bytes.clone());
        assert_eq!(uid.as_bytes(), &bytes[..]);
    }

    #[test]
    fn test_card_uid_format_hex() {
        let uid = CardUid::new(vec![0x04, 0xA3, 0xB2, 0xC1]);
        assert_eq!(uid.format_hex(), "04:A3:B2:C1");
    }

    #[test]
    fn test_card_uid_format_hex_single_byte() {
        let uid = CardUid::new(vec![0xFF]);
        assert_eq!(uid.format_hex(), "FF");
    }

    #[test]
    fn test_card_uid_format_hex_empty() {
        let uid = CardUid::new(vec![]);
        assert_eq!(uid.format_hex(), "");
    }

    #[test]
    fn test_card_uid_display() {
        let uid = CardUid::new(vec![0x01, 0x02, 0x03, 0x04]);
        assert_eq!(format!("{uid}"), "01:02:03:04");
    }

    #[test]
    fn test_card_uid_to_decimal() {
        let uid = CardUid::new(vec![0x01, 0x02, 0x03, 0x04]);
        assert_eq!(uid.to_decimal(), 16909060);
    }

    #[test]
    fn test_card_uid_to_decimal_single_byte() {
        let uid = CardUid::new(vec![0xFF]);
        assert_eq!(uid.to_decimal(), 255);
    }

    #[test]
    fn test_card_uid_to_decimal_empty() {
        let uid = CardUid::new(vec![]);
        assert_eq!(uid.to_decimal(), 0);
    }

    #[test]
    fn test_card_uid_to_decimal_real_example() {
        // Teste com UID real: 31:85:BB:3F
        let uid = CardUid::new(vec![0x31, 0x85, 0xBB, 0x3F]);
        assert_eq!(uid.to_decimal(), 830847807);
    }

    #[test]
    fn test_card_uid_equality() {
        let uid1 = CardUid::new(vec![0x01, 0x02, 0x03]);
        let uid2 = CardUid::new(vec![0x01, 0x02, 0x03]);
        let uid3 = CardUid::new(vec![0x04, 0x05, 0x06]);

        assert_eq!(uid1, uid2);
        assert_ne!(uid1, uid3);
    }

    #[test]
    fn test_parse_uid_response_valid() {
        let response = vec![0x04, 0xA3, 0xB2, 0xC1, 0x90, 0x00];
        let result = RfidReader::parse_uid_response(&response);

        assert!(result.is_ok());
        let uid = result.unwrap();
        assert_eq!(uid.as_bytes(), &[0x04, 0xA3, 0xB2, 0xC1]);
    }

    #[test]
    fn test_parse_uid_response_invalid_status() {
        let response = vec![0x04, 0xA3, 0x63, 0x00];
        let result = RfidReader::parse_uid_response(&response);

        assert!(result.is_err());
        match result {
            Err(ReaderError::UnexpectedStatusWord { sw1, sw2 }) => {
                assert_eq!(sw1, 0x63);
                assert_eq!(sw2, 0x00);
            }
            _ => panic!("Expected UnexpectedStatusWord error"),
        }
    }

    #[test]
    fn test_parse_uid_response_too_short() {
        let response = vec![0x90];
        let result = RfidReader::parse_uid_response(&response);

        assert!(result.is_err());
        assert!(matches!(result, Err(ReaderError::InvalidResponse)));
    }

    #[test]
    fn test_parse_uid_response_empty() {
        let response = vec![];
        let result = RfidReader::parse_uid_response(&response);

        assert!(result.is_err());
        assert!(matches!(result, Err(ReaderError::InvalidResponse)));
    }

    #[test]
    fn test_card_status_equality() {
        assert_eq!(CardStatus::Present, CardStatus::Present);
        assert_eq!(CardStatus::Absent, CardStatus::Absent);
        assert_ne!(CardStatus::Present, CardStatus::Absent);
    }
}
