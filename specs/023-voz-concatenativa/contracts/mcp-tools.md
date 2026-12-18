# Contract: herramientas MCP (cambios)

Bancos en `<carpeta>/voz/bancos/<nombre>/`. Ninguna herramienta escribe ni borra ahí: los bancos los copia
el usuario.

- `list_files`: `"voz"` suma `"banks": [ { "name", "scheme", "fragments" } ]`.
- `voz_save_preset`, `voz_save_score`: aceptan `"bank": "<nombre>"` y `"engine"`.
- `voz_render`: acepta `"bank"` y `"engine"`; el resultado suma `"bank_warnings"`.
- Herramienta nueva `voz_bank_info`: `{ "bank": "<nombre>" }` → el informe de `sinte-voz banco info` en JSON.

Al implementarlas, se copian al contrato de la spec 020 y a `TOOLS`.
