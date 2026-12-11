## Summary

<!-- Briefly describe what this PR does and why. -->

## Related Issue

<!-- Closes #... -->

## Checklist

- [ ] `npm test` and `npm run build` pass locally
- [ ] `cargo test --manifest-path src-tauri/Cargo.toml --features desktop` passes (or verified in CI)
- [ ] Any new or modified UI strings are updated in both `zh-CN` and `en-US` in `src/i18n/messages.ts`
- [ ] No secrets, private keys, or sensitive runtime files are included
