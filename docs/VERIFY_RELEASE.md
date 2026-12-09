# 配布物の検証手順

Rowly の配布物（Windows の ZIP、Linux の TAR.GZ）が、このリポジトリの CI で作られたこと、途中で改ざんされていないことを確かめる手順です。

## 0. 先に知っておくこと

- Windows の `rowly.exe` と `rowly-excel-bridge.exe` は、**自己署名証明書（発行者名 `Tomiya`）**で署名しています。信頼された認証局が発行した証明書ではありません。
- そのため、Windows で実行すると、発行元が確認できないという警告が出ることがあります。
- 署名は、ファイルが作成後に書き換えられていないことを示します。発行者の身元を第三者が保証するものではありません。
- 作成元の確認は、手順 2 の Artifact Attestation で行えます。

## 1. ファイルの SHA-256 を確かめる

リリースに含まれる `SHA256SUMS` を、配布物と同じフォルダに置いてから実行します。

```bash
sha256sum -c SHA256SUMS
```

すべて `OK` と表示されれば、配布物がリリース時のものと一致しています。

## 2. Artifact Attestation で作成元を確かめる

GitHub CLI（`gh`）を使います。

```bash
gh attestation verify rowly-linux-x86_64.tar.gz --repo tomiya7688/rowly
gh attestation verify rowly-windows-x86_64.zip --repo tomiya7688/rowly
gh attestation verify SHA256SUMS --repo tomiya7688/rowly
```

`Verification succeeded` と表示されれば、このリポジトリの CI が作った成果物です。

## 3. Windows の署名を確かめる（任意）

リポジトリの `signing/rowly-signing-cert.pem`（公開証明書）を使います。ZIP を展開した後、次を実行します。

```bash
osslsigncode verify -CAfile rowly-signing-cert.pem -in rowly.exe
osslsigncode verify -CAfile rowly-signing-cert.pem -in rowly-excel-bridge.exe
```

`Signature verification: ok` と表示されれば、この証明書で署名されています。

## 4. 検証に失敗したら

- 手順 1 が失敗したら、ダウンロードし直してください。
- 手順 2 が失敗したら、そのファイルは使わず、リポジトリの Issue で報告してください。
