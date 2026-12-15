# Specification Quality Checklist: Sinte Sampler en el navegador (017)

**Purpose**: validar que la spec está completa antes de planificar
**Created**: 2026-12-15
**Feature**: [spec.md](../spec.md)

## Content Quality

- [x] Describe qué y por qué, no cómo (los detalles técnicos van en plan.md y research.md)
- [x] Escrita para quien toca el sampler, no solo para quien la programa
- [x] Todas las secciones obligatorias están completas

## Requirement Completeness

- [x] No quedan marcadores [NEEDS CLARIFICATION]
- [x] Los requisitos se pueden probar y no son ambiguos
- [x] Los criterios de éxito se pueden medir
- [x] Los escenarios de aceptación están definidos
- [x] Los casos límite están identificados (archivo no válido, demasiado grande, sample que falta, selector cancelado)
- [x] El alcance está acotado (Fuera de alcance)
- [x] Dependencias y supuestos identificados (spec 015, navegadores, servidor estático)

## Feature Readiness

- [x] Cada requisito funcional tiene criterio de aceptación
- [x] Las historias cubren los flujos principales (tocar un sample, presets, MIDI)
- [x] La spec no filtra detalles de implementación salvo los contratos del sitio, del preset y de los samples

## Notes

- La prueba en un navegador real con WebGL y un controlador MIDI queda pendiente (quickstart).
