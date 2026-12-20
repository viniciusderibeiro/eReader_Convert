# Instalar e atualizar

[← Voltar ao README](../README.md)

## Instalar

**Windows:** dê dois cliques em `eReader Convert_<versão>_x64-setup.exe`. Não é preciso ser
administrador. O setup não tem assinatura digital, então o Windows pode mostrar "O Windows
protegeu o computador": se você confia na origem do arquivo, clique em **Mais informações** e
**Executar assim mesmo**.

**Linux:** na pasta do arquivo, execute:

```bash
sudo apt install "./eReader Convert_<versão>_amd64.deb"          # Debian, Ubuntu
sudo dnf install "./eReader Convert-<versão>-1.x86_64.rpm"       # Fedora
```

Para usar OCR no Windows, instale também o [Tesseract](desenvolvimento.md#tesseract-ocr). No Linux, ele é
instalado junto.

## Atualizar

1. Feche o eReader Convert.
2. Execute o setup da versão nova, do mesmo modo que na instalação. Não é preciso desinstalar antes.

No Windows, o setup avisa que há uma versão anterior e pergunta se deve desinstalá-la primeiro. As duas
opções servem; se o desinstalador abrir, **não marque** a opção de apagar os dados do aplicativo.

Configurações, presets e histórico são mantidos. A versão instalada aparece em **Configurações → Sobre**.

O aplicativo não procura atualizações sozinho: ele funciona sem internet.

## Gerar um setup novo

Para quem altera o código, com os [pré-requisitos](desenvolvimento.md#pré-requisitos) instalados:

```bash
npm version patch --no-git-tag-version     # 0.1.0 → 0.1.1
npm run setup
```

O comando informa cada etapa. A compilação é a mais longa: na primeira vez, pode passar de meia hora em
computadores com pouca memória; nas seguintes, só o que mudou é compilado.

O arquivo aparece em [`setup/`](../setup/LEIA-ME.md). Aumente a versão a cada entrega: é
por ela que o setup reconhece uma atualização. O número fica só no `package.json`.
