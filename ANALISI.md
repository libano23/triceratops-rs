# Analisi del progetto Triceratops

**Versione:** 0.5.2  
**Branch analizzato:** `import-units`  
**Data:** 29 novembre 2026

---

## Sommario

Triceratops è un modellatore NURBS open source scritto in Rust, con kernel geometrico proprio,
Booleane esatte, editor visuale Locust, integrazione MCP e supporto nativo ai file `.3dm`.

Il progetto è tecnicamente solido e sopra la media per un CAD open source: architettura a crate
ben separata, suite di test ampia, documentazione curata e una gestione non banale delle
operazioni lunghe in background.

Le criticità principali non riguardano la geometria, ma:

1. **sicurezza della superficie MCP**, che può eseguire programmi e scrivere file arbitrari;
2. **integrità dei dati** in salvataggio, apertura e recupero degli autosave;
3. **robustezza verso file non fidati**, con possibilità di panic, OOM o UB in alcuni importer;
4. **consumo di memoria dell'undo**, basato su copie complete dello stato;
5. **tolleranze geometriche fisse** che ignorano la tolleranza impostata nel documento.

---

## Verifiche eseguite

| Controllo | Esito |
|---|---|
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Pulito |
| `cargo test --workspace --locked` | 560 test passati, 1 ignorato |
| `cargo test -p triceratops --no-default-features --locked` | 345 test passati |
| `cargo check -p triceratops --no-default-features --locked` | Compila |
| `cargo fmt --all -- --check` | Fallisce: 139 file con diff, circa 4.000 blocchi |
| Test ignorato | `tri-geom::mesh_csg::dense_spheres_stop_within_budget` (test di memoria/performance da eseguire a mano) |

La suite include test geometrici, round-trip di tutti i formati, flow test delle command line,
acceptance test del kernel esatto, test MCP e test della socket locale.

---

## Punti di forza

- **Architettura a crate chiara**:
  - `tri-geom`: kernel NURBS, curve, superfici, B-rep, mesh, Booleane.
  - `tri-doc`: documento, layer, undo, storia, formati.
  - `tri-kernel`: integrazione con il kernel esatto solidcore.
  - `triceratops`: applicazione, renderer, UI, comandi, Locust, MCP.
  - `on3dm`: binding a openNURBS per i file `.3dm`.
- **Kernel NURBS reale**, non un wrapper: proiezioni, trimming, split di regioni, Booleane
  esatte con fallback mesh-CSG.
- **Test suite ampia e significativa**, inclusi test volumetrici e fuzz test sulle Booleane.
- **Job in background** con avanzamento, cancellazione con Esc e applicazione del risultato
  sul thread UI.
- **MCP ben congegnato lato trasporto**: socket locale su Unix, permessi 0700/0600,
  handshake di versione, gestione di richieste concorrenti.
- **Documentazione molto ricca**: `docs/FEATURES.md`, changelog, note di release,
  documenti di design.
- **CI Linux e Windows** con clippy, test e smoke test MCP.
- **Messaggi d'errore** generalmente espliciti e utili.
- **Uso contenuto di `unsafe`**: solo l'FFI di `on3dm` e una chiamata `geteuid`.

---

## Problemi per severità

### Critico — L'MCP può eseguire programmi e scrivere file arbitrari

Il tool MCP `run_commands` accetta command line arbitrarie e non applica una allowlist.
In modalità assistente vengono bloccati solo i comandi che aprirebbero un dialog, non quelli
che eseguono processi o scrivono file.

Esempi concreti:

- `Run` avvia un eseguibile arbitrario:
  - `crates/app/src/commands/registry.rs:941`
  - `crates/app/src/commands/simple.rs:583`
- `RunPythonScript` esegue `python3` su un file arbitrario:
  - `crates/app/src/commands/registry.rs:933`
  - `crates/app/src/commands/simple.rs:540`
- `ExportClippingDrawings` e `ExportClippingSectionInfo` scrivono su path arbitrari senza dialog:
  - `crates/app/src/commands/registry.rs:779-780`
  - `crates/app/src/commands/ui_cmds.rs:831-863`
- `Save` su un documento già salvato e `IncrementalSave` scrivono senza dialog:
  - `crates/app/src/commands/registry.rs:1105-1106`
  - `crates/app/src/app.rs:4020`, `4702`
- `SaveWindowLayout`, `ExportRuiFile`, `SetWorkingFolder`, `ReadCommandFile`,
  `LoadScript` e `RunScript` offrono altri percorsi di lettura, scrittura o esecuzione.
- `file_dialog_blocked` copre solo i comandi che chiedono un file:
  - `crates/app/src/app.rs:4683`

Gli assistenti sono inoltre **abilitati di default**:

- `crates/app/src/app.rs:467`, `848`

Il README afferma che i comandi che richiedono un file vengono rifiutati
(`README.md:147`), ma `Save` con un path esistente non viene rifiutato; nemmeno
`IncrementalSave`.

**Rischio:** un client MCP locale, o un LLM soggetto a prompt injection tramite nomi di oggetti
e note lette dal documento, può trasformare una richiesta di modellazione in esecuzione di codice
locale. I permessi della socket Unix proteggono da altri utenti, non dal client MCP stesso.

**Raccomandazioni:**

1. Impostare `allow_assistants = false` di default, oppure richiedere un consenso esplicito
   al primo collegamento.
2. Introdurre una politica di capability a livello di comando. In `assistant_mode` rifiutare
   almeno:
   - `Run`, `RunPythonScript`, `EditPythonScript`, `LoadScript`, `RunScript`, `ReadCommandFile`
   - `Save`, `SaveAs`, `SaveACopy`, `IncrementalSave`
   - `Export*`, `SaveWindowLayout`, `WindowLayout`, `ExportRuiFile`
   - `SetWorkingFolder`
3. Aggiungere test MCP che verifichino il rifiuto di questi comandi.
4. Correggere il README o implementare davvero il blocco.

Su Windows, `is_private` restituisce sempre `true` e `restrict` è no-op
(`crates/app/src/mcp/socket.rs:70-80`): la garanzia "solo programmi eseguiti come te" non è
applicata esplicitamente alle named pipe. Verificare e irrigidire l'ACL.

---

### Alto — Salvataggio principale non atomico

Il salvataggio del documento scrive direttamente sul file di destinazione:

- `crates/app/src/app.rs:4020-4042`
- `crates/doc/src/io.rs:42` (`std::fs::write`)
- `crates/doc/src/io3dm.rs:175` (openNURBS scrive direttamente)

Un crash, un'interruzione di corrente o un errore a metà scrittura può lasciare il file corrotto
o troncato.

L'autosave usa già il pattern corretto: file temporaneo, poi rename
(`crates/app/src/autosave.rs:88-95`).

**Raccomandazione:** riusare lo stesso schema in `file_save`, `file_save_copy` e nel salvataggio
`.tri`: scrivere su `<file>.tmp` nella stessa directory, chiamare `sync_all`, poi `rename`.

---

### Alto — Aprire un file non nativo può svuotare il documento corrente

In `open_path`, per i formati non `.3dm`/`.tri`:

- `crates/app/src/app.rs:3759-3785`

il documento viene sostituito **prima** dell'import:

```rust
self.doc = Document::new();
match self.import_into(&path) { ... }
```

Se l'import fallisce, il documento aperto è già stato rimpiazzato con uno vuoto. Anche se prima
è stato mostrato il prompt "Salva modifiche?", l'utente resta con una finestra vuota.

**Raccomandazione:** importare in un `Document` temporaneo e sostituire il documento solo dopo
il successo; in caso di errore ripristinare quello precedente.

---

### Alto — Il recupero autosave cancella il file anche se l'apertura fallisce

`open_recovered`:

- `crates/app/src/app.rs:3966-3972`

esegue `open_path`, che non restituisce alcun esito, e poi rimuove sempre il file:

```rust
self.open_path(path.to_path_buf());
...
let _ = std::fs::remove_file(path);
```

Se il file di autosave è corrotto, il recupero fallisce ma l'unica copia disponibile viene
eliminata.

**Raccomandazione:** far restituire a `open_path` un `Result` o un `bool` e cancellare
l'autosave solo dopo un'apertura riuscita.

---

### Alto — Collisione dei nomi dei file di autosave

`crates/app/src/autosave.rs:18-20` usa solo il nome del file:

```text
<stem>.autosave.3dm
```

Due documenti con lo stesso nome in cartelle diverse, o due finestre aperte sullo stesso nome,
scrivono sullo stesso autosave. L'ultima scrittura vince e il recupero può proporre il modello
sbagliato.

**Raccomandazione:** includere nell'autosave un hash del path canonico completo e, per i
documenti nuovi, un identificatore di sessione.

---

### Alto — Undo memorizza copie complete dello stato, fino a 200

`crates/doc/src/lib.rs:773-790`:

- ogni `begin_undo` clona l'intero `State` (oggetti, mesh, B-rep, storia, blocchi);
- lo stack è limitato a 200 elementi, ma non alla memoria occupata.

Per un modello con mesh pesanti o molti B-rep, 200 snapshot completi possono significare
gigabyte di RAM e un peggioramento progressivo delle prestazioni.

**Raccomandazione:** passare a undo per delta o copy-on-write, oppure limitare lo stack anche
in base alla memoria stimata. Nel frattempo, ridurre il limite o serializzare gli stati più
vecchi.

---

### Medio-alto — La tolleranza del documento viene ignorata dalle Booleane

Le Booleane usano una tolleranza fissa:

- `crates/app/src/commands/misc4.rs:289` e `317`
- `crates/geom/src/brep_boolean.rs:162` (`DEFAULT_TOLERANCE = 1e-3`)

La documentazione invece afferma che le intersezioni sono raffinate alla tolleranza del modello:

- `docs/FEATURES.md:182-184`

Con un documento in metri, `1e-3` significa 1 mm; con un particolare da 1 mm, è una tolleranza
enorme in proporzione. Anche il `chord` usato per convertire il risultato esatto in B-rep usa
lo stesso valore fisso.

**Raccomandazione:** passare `doc.settings.absolute_tolerance` (con eventuale clamp e scala) a
`brep_boolean_exact`, `brep_boolean_verbose` e `to_brep`. Se il valore fisso è una scelta
deliberata per compatibilità con il fallback mesh, documentarlo esplicitamente.

---

### Medio — File non fidati possono causare panic o consumo eccessivo di memoria

Diversi punti accettano dati senza validazione:

- **Formato nativo `.tri`:** `NurbsCurve`, `NurbsSurface`, `Face`, `Brep` e `Mesh` derivano
  `Deserialize` senza validazione (`crates/geom/src/curve.rs:8`,
  `crates/geom/src/surface.rs:9`, `crates/geom/src/brep.rs:13`,
  `crates/geom/src/mesh.rs:8`). Un `.tri` con conteggi incoerenti o indici fuori range può
  far panicare `NurbsCurve::point_at`, `Mesh::triangle`, ecc.
- `doc::io::load` controlla solo `format` e `version` (`crates/doc/src/io.rs:55`).
- `current_layer` non viene validato al caricamento; `misc6.rs:592` indicizza
  `layers()[current_layer]`.
- Il parser ZIP scritto a mano per 3MF ha slice non controllate
  (`crates/doc/src/formats/mod.rs:348-420`): in particolare
  `bytes[p + 46..p + 46 + nlen]` controlla solo `p + 46`, non `nlen`; la decompressione
  non ha limite, quindi è possibile uno zip bomb.
- `PLY`, `OFF` e `GTS` allocano `Vec::with_capacity(nv)` da un numero letto dall'header:
  un file ostile può causare OOM.
- Numerosi `partial_cmp(...).unwrap()` su distanze o parametri possono panicare se un file
  contiene NaN o Inf. Esempi: `crates/geom/src/curve_ops.rs:147`,
  `crates/geom/src/surface_ops.rs:116`, `crates/geom/src/brep_boolean.rs:349`.

**Raccomandazioni:**

- validare NURBS e mesh al caricamento, con `#[serde(try_from = "...")]` o una funzione
  `validate()` esplicita;
- limitare dimensioni e numero di elementi durante l'import;
- usare `f64::total_cmp` invece di `partial_cmp().unwrap()`;
- controllare tutti gli offset nel parser ZIP e limitare la dimensione decompressa;
- aggiungere fuzz test per `.tri`, 3MF/ZIP, OBJ, PLY, STL e `on3dm`.

---

### Medio — FFI `on3dm`: puntatori e lunghezze non verificati

In `crates/on3dm/src/lib.rs`:

- `read_surface` usa `from_raw_parts` senza controllare null o lunghezza: righe 202, 216-217;
- `on3dm_object_point` viene dereferenziato senza null check: riga 252;
- curve, loop e mesh usano `from_raw_parts` con conteggi provenienti dal C shim: righe 259,
  266, 287, 306-307;
- `full_knots` indicizza `[0]` e `[len - 1]` senza verificare che il vettore abbia almeno due
  elementi: riga 188.

Con openNURBS valido è improbabile, ma il wrapper Rust non dovrebbe fidarsi ciecamente del
C shim. Un `.3dm` corrotto o un bug nel shim può trasformarsi in UB o panic.

**Raccomandazione:** controllare `ptr.is_null()` e le lunghezze prima di costruire slice; per
lunghezza zero usare `NonNull::dangling()` o una slice vuota statica; validare `order >= 1`,
`knot_count >= 2` e `control_points` non vuoti.

---

### Medio — Bounding box dei blocchi annidati errata e ricorsione senza guardia

`Document::object_bbox`:

- `crates/doc/src/lib.rs:564-580`

gestisce un solo livello di annidamento. Per un `Geometry::Instance` dentro un blocco,
`g2.bounding_box()` restituisce `BoundingBox::EMPTY`, quindi lo zoom o l'estensione del blocco
annidato è sbagliato.

Inoltre `instance_geometry` (`crates/doc/src/lib.rs:583-603`) ricorre senza un set di visitati:
un `.tri` costruito con un blocco che contiene se stesso provoca ricorsione infinita e stack
overflow.

**Raccomandazione:** helper ricorsivo con limite di profondità e set di indici già visitati,
usato sia per il bounding box sia per `instance_geometry`. Validare i cicli anche al caricamento.

---

### Medio — Il salvataggio non normalizza l'estensione

`file_save` (`crates/app/src/app.rs:4040-4042`) aggiunge `.3dm` solo se l'estensione è assente.
Se l'utente digita `part.stl`, il codice sceglie `io::save` (JSON nativo) e scrive un file
chiamato `.stl`. Il percorso Export usa `with_type_extension`, ma Save no.

**Raccomandazione:** usare la stessa normalizzazione dell'export: se l'estensione non è tra
`.3dm` e `.tri`, forzare `.3dm` o `.tri` in base al filtro scelto.

---

### Medio — Licenze di terze parti non incluse nei pacchetti

Il progetto è MIT, ma:

- `solidcore` è **Apache-2.0** e include `NOTICE` e `ATTRIBUTION`;
- `cadcraft` è MIT/Apache-2.0;
- openNURBS ha la propria licenza McNeel più zlib.

I pacchetti non copiano nessuna licenza:

- `scripts/package-linux.sh:28-31`: solo binario, desktop file e icona;
- `scripts/package-windows.ps1:20-21`: solo `.exe` e `README.md`.

Inoltre `docs/FEATURES.md:9` etichetta openNURBS come "MIT", che non è corretto.

**Raccomandazione:** creare `THIRD_PARTY_NOTICES.md` e includere in AppImage e zip:

- `LICENSE` del progetto;
- licenza openNURBS e zlib;
- `LICENSE` e `NOTICE` Apache di solidcore;
- licenze di cadcraft.

Aggiungere un controllo in CI.

---

### Basso — Documentazione e catalogo leggermente disallineati

- `README.md:248-255`: la tabella "Project layout" non elenca `crates/kernel`, che è un crate
  membro e contiene l'integrazione solidcore.
- `docs/FEATURES.md:58`: dice 1069 comandi; `README.md:33` e il catalogo dicono 1070.
- `docs/FEATURES.md:67`: descrive ancora
  `BooleanUnion/Difference/Intersection (mesh based)`, mentre la pipeline attuale è esatta con
  fallback mesh.
- `docs/commands.json`: manca `CheckForUpdates`.
- Il README afferma che `Save` è rifiutato agli assistenti, ma non è vero quando il documento
  ha già un path.

---

### Basso — Formattazione non standardizzata e file molto grandi

`cargo fmt --all -- --check` fallisce su 139 file. Non c'è `rustfmt.toml` né un controllo in CI.

Alcuni file sono molto grandi:

- `crates/app/src/app.rs`: circa 6.200 righe;
- `crates/app/src/commands/flow_tests.rs`: circa 3.300 righe;
- `crates/app/src/commands/create.rs`: circa 2.600 righe;
- `crates/app/src/commands/registry.rs`: circa 1.400 righe con oltre 1.100 match arm;
- i moduli `misc2.rs` … `misc8.rs` hanno nomi poco descrittivi.

**Raccomandazioni:**

- se lo stile compatto è voluto, documentarlo e aggiungere un `rustfmt.toml` con `max_width`
  alto, oppure disabilitare esplicitamente `cargo fmt` in CI;
- se si vuole standardizzare, fare un commit separato di solo formatting e poi aggiungere
  `cargo fmt --check` in CI;
- valutare di spezzare `App` in sottosistemi e di rinominare i moduli `misc*`.

---

### Basso — Supply chain e riproducibilità

- `solidcore` è fissato a una revisione: bene.
- `cadcraft` invece è preso dal branch senza `rev` (`Cargo.toml`): il `Cargo.lock` lo blocca,
  ma `cargo update` può spostarlo. Conviene fissare una revisione come per solidcore.
- `scripts/package-linux.sh:46` scarica `appimagetool` senza checksum.
- Le GitHub Action non sono pinnate a SHA.
- Manca `cargo-deny` o `cargo-audit` per licenze e vulnerabilità.

---

## Booleane e limitazioni dichiarate

Il changelog dichiara ancora **3 fallimenti su 40** nello sweep "prismi laterali"
(`CHANGELOG.md`; test `polygon_prism_minus_sideways_ellipse_prism`). Il test ammette
`fails.len() <= 3`: è un'ottima pratica di non regressione, ma la limitazione va comunicata
chiaramente anche nelle limitazioni del README.

Altre limitazioni note e già documentate:

- trim curve come polilinee in UV;
- `Shell` e `FilletEdge` solo su facce planari;
- STEP import di superfici periodiche scritte dal kernel ancora debole;
- SubD come mesh smooth;
- nessun supporto macOS.

Sono coerenti con la documentazione, ma il README principale potrebbe rimandare esplicitamente
a queste limitazioni.

---

## Priorità consigliate

1. **MCP:** default off, allowlist/denylist per `assistant_mode`, blocco di
   `Run`/`RunPythonScript`/`Export*`/`Save*`, test di sicurezza e README corretto.
2. **Integrità dati:** salvataggio atomico, `open_path` transazionale, `open_recovered` che
   cancella solo dopo successo, autosave con nome univoco.
3. **Undo:** limite per memoria o delta.
4. **Validazione input:** `.tri`, import mesh, ZIP, NaN/Inf, `current_layer`, blocchi ciclici
   e FFI.
5. **Tolleranze:** usare la tolleranza del documento nelle Booleane.
6. **Licenze e documentazione:** notices nei pacchetti, correzioni a README, `FEATURES.md` e
   `commands.json`.
7. **Qualità:** decidere la politica `rustfmt`, aggiungere controlli CI, `cargo-deny` e fuzz
   test.
8. **Prestazioni:** evitare i cloni completi in autosave e i fingerprint MCP su modelli grandi.

---

## Conclusione

La parte geometrica e l'organizzazione generale sono di buon livello; la suite di test è uno
dei punti più forti.

Prima di considerare Triceratops sicuro per impostazione predefinita servono due interventi:
**chiudere la superficie di comandi MCP** e **rendere robusto il ciclo di salvataggio e recupero
dei file**. Sono correzioni relativamente contenute rispetto al valore che aggiungono.
