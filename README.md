# Leitor MIFARE

Biblioteca e aplicação CLI para leitura de cartões RFID MIFARE usando leitores PC/SC compatíveis.

## Características

- Leitura contínua de cartões MIFARE
- Detecção automática de inserção e remoção de cartões
- Múltiplos formatos de saída (hexadecimal e decimal)
- Modo verbose para depuração
- Interface CLI limpa e intuitiva
- Biblioteca reutilizável para integração em outros projetos

## Requisitos

- Rust 1.90 ou superior (Edition 2024)
- Leitor RFID compatível com PC/SC (ex: ACR122U)
- Driver PC/SC instalado no sistema:
  - Linux: `pcscd` (geralmente instalado por padrão)
  - macOS: Suporte nativo
  - Windows: Suporte nativo

### Instalação do pcscd (Linux)

```bash
# Debian/Ubuntu
sudo apt-get install pcscd libpcsclite-dev

# Arch Linux
sudo pacman -S pcsclite

# Fedora
sudo dnf install pcsc-lite pcsc-lite-devel
```

## Instalação

```bash
git clone <repository-url>
cd leitor_mifare
cargo build --release
```

O binário compilado estará em `target/release/leitor_mifare`.

## Uso

### Modo Padrão (Silencioso)

Imprime apenas o UID de cada cartão detectado em formato hexadecimal:

```bash
cargo run
# ou
./target/release/leitor_mifare
```

**Saída:**
```
31:85:BB:3F
B2:34:BC:3F
```

### Modo Verbose

Exibe mensagens detalhadas durante a operação:

```bash
cargo run -- --verbose
# ou
./target/release/leitor_mifare -v
```

**Saída:**
```
=== Leitor RFID Continuo ===

Usando leitor: ACS ACR122U 00 00

Aguardando cartoes... (Ctrl+C para sair)

-----------------------------
UID detectado: 31:85:BB:3F
-----------------------------

Cartao removido. Aguardando proximo...

-----------------------------
UID detectado: B2:34:BC:3F
-----------------------------

Cartao removido. Aguardando proximo...
```

### Formato Inteiro

Converte o UID para número decimal:

```bash
cargo run -- --format integer
# ou
./target/release/leitor_mifare -f integer
```

**Saída:**
```
830847807
2993871935
```

### Combinações

Verbose + formato inteiro:

```bash
cargo run -- --verbose --format integer
# ou
./target/release/leitor_mifare -v -f integer
```

**Saída:**
```
=== Leitor RFID Continuo ===

Usando leitor: ACS ACR122U 00 00

Aguardando cartoes... (Ctrl+C para sair)

-----------------------------
UID detectado: 830847807
-----------------------------

Cartao removido. Aguardando proximo...
```

## Opções de Linha de Comando

```
Leitor de cartões RFID MIFARE

Usage: leitor_mifare [OPTIONS]

Options:
  -v, --verbose              Modo verbose - exibe mensagens detalhadas
  -f, --format <FORMAT>      Formato de saída do UID [default: raw]
                             Valores possíveis: raw, integer
  -h, --help                 Exibe ajuda
  -V, --version              Exibe versão
```

## Uso como Biblioteca

Adicione ao seu `Cargo.toml`:

```toml
[dependencies]
leitor_mifare = { path = "../leitor_mifare" }
```

Exemplo de código:

```rust
use leitor_mifare::{RfidReader, CardUid};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Inicializa o leitor
    let reader = RfidReader::new()?;

    println!("Usando leitor: {}", reader.reader_name());

    // Aguarda um cartão
    if let Some(uid) = reader.wait_for_card()? {
        // Formato hexadecimal
        println!("UID (hex): {}", uid.format_hex());

        // Formato decimal
        println!("UID (dec): {}", uid.to_decimal());

        // Aguarda remoção
        reader.wait_for_card_removal()?;
    }

    Ok(())
}
```

## API da Biblioteca

### Tipos Principais

- `RfidReader`: Gerencia a comunicação com o leitor
- `CardUid`: Representa o UID de um cartão
- `ReaderError`: Erros específicos da biblioteca
- `CardStatus`: Status de presença do cartão (Present/Absent)

### Métodos do RfidReader

- `new()`: Cria uma nova instância
- `reader_name()`: Retorna o nome do leitor
- `wait_for_card()`: Aguarda e lê um cartão (bloqueante)
- `check_card_presence()`: Verifica presença sem bloquear
- `wait_for_card_removal()`: Aguarda remoção do cartão

### Métodos do CardUid

- `format_hex()`: Retorna UID em formato hex (ex: "31:85:BB:3F")
- `to_decimal()`: Converte para número decimal
- `as_bytes()`: Retorna os bytes brutos

## Desenvolvimento

### Executar Testes

```bash
cargo test
```

### Gerar Documentação

```bash
cargo doc --no-deps --open
```

### Verificar Qualidade do Código

```bash
# Clippy
cargo clippy -- -D warnings

# Formatação
cargo fmt --check
```

## Arquitetura

O projeto está organizado em:

- **src/lib.rs**: Biblioteca reutilizável com toda a lógica de leitura
- **src/main.rs**: Aplicação CLI que utiliza a biblioteca

## Exemplos de UIDs

Os cartões MIFARE Classic geralmente possuem UIDs de 4 ou 7 bytes:

- **4 bytes**: `31:85:BB:3F` = 830847807 (decimal)
- **4 bytes**: `B2:34:BC:3F` = 2993871935 (decimal)
- **7 bytes**: `04:A3:B2:C1:D2:E3:F4` = 1309504583099124 (decimal)

## Troubleshooting

### Erro: "Nenhum leitor PC/SC encontrado"

Verifique se:
1. O leitor está conectado
2. O serviço pcscd está rodando: `sudo systemctl status pcscd`
3. O leitor é detectado: `pcsc_scan`

### Erro: "Erro PC/SC: NoService"

Inicie o serviço pcscd:
```bash
sudo systemctl start pcscd
sudo systemctl enable pcscd
```

## Licença

Este projeto está sob licença MIT.

## Contribuindo

Contribuições são bem-vindas! Por favor:

1. Faça fork do projeto
2. Crie uma branch para sua feature (`git checkout -b feature/nova-funcionalidade`)
3. Commit suas mudanças (`git commit -am 'Adiciona nova funcionalidade'`)
4. Push para a branch (`git push origin feature/nova-funcionalidade`)
5. Abra um Pull Request