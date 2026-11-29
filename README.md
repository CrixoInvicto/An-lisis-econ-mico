# Analisis-economico

Finanzas: app de escritorio para Windows.

App personal de finanzas: Tauri 2 + React, base de datos SQLite cifrada con SQLCipher, gráficas ECharts en tema oscuro e interfaz en español. Diseño de referencia: documento "App finanzas personales Windows: diseño fase 1".

## Qué incluye este MVP

- **Base de datos cifrada** (SQLCipher, AES-256). La clave se genera al primer arranque y se guarda en el Credential Manager de Windows.
- **Importador del Excel de efectivo** (sección 0.6 del diseño). Lee el `.xlsx` **desde memoria**, nunca desde disco, y aplica las reglas de limpieza:
  - ignora los totales sueltos y los separadores tipo `2019,-----`, cuyo año usa como contexto;
  - completa las fechas sin año (`13/6`) con el año del contexto y suma un año si el mes retrocede;
  - hereda la fecha de la fila anterior cuando está vacía y la marca como *estimada*;
  - manda a **Revisar** las fechas imposibles (anteriores a 2000 o futuras), sin descartarlas;
  - no deduplica: la identidad de cada fila es su número de fila más un hash del contenido.
- **Categorización por reglas**: reglas por palabra completa en el concepto, mapeo editable de los grupos del Excel y aprendizaje de las correcciones manuales.
- **Traspasos de efectivo**: un "Banco" negativo se enlaza con su abono en Sabadell y un "Banco" positivo (cajero) con el cargo en el banco que sea (mismo importe, fecha ± 3 días), para no contarlo dos veces.
- **Dashboard**: gastos, ingresos, ahorro y patrimonio del mes, ingresos frente a gastos en 12 meses, gasto por categoría, evolución del patrimonio y saldos por cuenta.
- **Objetivos financieros**: importe meta, aportación mensual, % conseguido, proyección, si llega a la fecha meta y aportación necesaria. Incluye la plantilla "Casa" (entrada + gastos de compra).
- **Datos de ejemplo inventados** para probar la app sin cuentas. No contienen ningún dato real.

## Pendiente (stubs detrás de interfaces)

| Integración | Interfaz | Qué falta |
|---|---|---|
| Google (OAuth + Drive API, scope `drive.file`) | `integrations::google` | Proyecto de Google Cloud y cliente OAuth "Desktop" |
| Sabadell y Santander (Enable Banking, PSD2) | `integrations::enable_banking` | App en Enable Banking y vincular las cuentas |
| Trade Republic (pytr como sidecar, solo lectura) | `integrations::trade_republic` | Empaquetar pytr con PyInstaller e iniciar sesión |

Hasta entonces, los botones de sincronizar responden "no está configurado todavía". Nunca se guardan credenciales en el repositorio.

## Suposiciones [S]

Todas son configurables en **Ajustes → Reglas del Excel de efectivo**.

- ✅ Confirmado por Diego: un "Banco" negativo es efectivo ingresado en Banco Sabadell. Es un traspaso interno, no un gasto.
- ✅ Confirmado: un "Banco" positivo es una retirada de cajero (traspaso interno). El banco se deduce del cargo que case, en cualquier cuenta bancaria.
- [S] "Cash" es gasto en efectivo sin detalle y va a la categoría "Efectivo sin categorizar", con una sugerencia según el concepto.
- [S] Si no se encuentra la cabecera (Concepto, Fecha, Importe, Grupo, Notas), se usa ese orden de columnas.
- [S] El patrimonio es la suma de los movimientos de cada cuenta. La valoración de la cartera de Trade Republic llega en la fase 3.
- [S] Plantilla "Casa": los gastos de compra en España suelen sumar un 8-12 % según la comunidad autónoma. Es una cifra orientativa.

## Estructura

```
crates/finanzas-core/   Núcleo en Rust, sin interfaz y con tests
  src/db.rs             SQLCipher, esquema y consultas
  src/excel.rs          Importador del .xlsx (reglas 0.6)
  src/categorize.rs     Reglas, grupos y aprendizaje
  src/transfers.rs      Enlace "Banco" ↔ Sabadell
  src/goals.rs          Objetivos y proyecciones
  src/dashboard.rs      Consultas del dashboard
  src/integrations/     Interfaces y stubs (Google, Enable Banking, Trade Republic)
  src/sample.rs         Datos de ejemplo inventados
src-tauri/              App Tauri 2 (comandos IPC y clave en Credential Manager)
src/                    Interfaz React + ECharts
```

## Desarrollo

Requisitos: Rust estable, Node 22 y, en Windows, WebView2 (viene con Windows 11).

```bash
npm install
npm run tauri dev        # app de escritorio
npm run dev              # solo la interfaz en el navegador, con datos inventados (mock)
cargo test --workspace   # tests del núcleo
npm run fixture          # regenera los datos del mock desde el núcleo
npx tauri build          # instalador (NSIS/MSI)
```

GitHub Actions ejecuta los tests en Linux y genera el instalador de Windows como artefacto de cada ejecución (`finanzas-windows`).
