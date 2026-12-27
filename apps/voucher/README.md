# Voucher, the app

## A development build's Ledger

A build can carry a Ledger's address and public key, so it opens already connected. They come from the environment, so neither is committed. A connection saved in Setup wins over them:

```sh
export VOUCHER_LEDGER_URL=http://<ledger-tailscale-address>:8787
export VOUCHER_LEDGER_PUBLIC_KEY=$(cat <ledger-data-dir>/public.key)
npx tauri android build --debug --apk --target x86_64
```
