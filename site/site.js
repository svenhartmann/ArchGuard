'use strict';
const german = document.documentElement.lang === 'de';
const assetBase = new URL('assets/', document.currentScript.src);

const heroViews = {
  world: {
    file: 'world.png',
    label: 'ArchGuard / WORLD VIEW',
    caption: german
      ? '<b>World View</b> · Apache Commons Collections — 3 Zyklusgruppen direkt bis zur Code-Zeile'
      : '<b>World View</b> · Apache Commons Collections — 3 cycle groups traced to source',
    alt: german
      ? 'Apache Commons Collections in der ArchGuard World View: Pakete als Bezirke, Abhängigkeiten als Kanten, Paket-Zyklen in Rot'
      : "Apache Commons Collections in ArchGuard's World View: packages as districts, dependencies as edges, package cycles highlighted in red"
  },
  'eshop-world': {
    file: 'eshop-world.png',
    label: 'ArchGuard / SERVICE MAP',
    caption: german
      ? '<b>Service-Karte</b> · Microsoft eShop — Event-Zyklus über 3 Services in .NET Aspire &amp; RabbitMQ'
      : '<b>Service Map</b> · Microsoft eShop — 3-service event cycle traced across .NET Aspire &amp; RabbitMQ',
    alt: german
      ? 'Microsoft eShop Services und Infrastruktur in der ArchGuard Service-Karte mit markiertem Event-Zyklus'
      : 'Microsoft eShop services and infrastructure in the ArchGuard service map with an inferred event cycle'
  }
};

const views = {
  'world-complexity': {
    file: 'world-complexity.png',
    title: german ? 'Komplexitäts-Hotspots sofort erkennen' : 'Spot complexity hotspots on the map',
    description: german
      ? 'Sieh auf einen Blick, in welchen Paketen sich Komplexität, Kopplung und Zyklen ballen — und springe direkt zu den Klassen mit dem größten Hebel.'
      : 'See which packages accumulate branching complexity, coupling and cycles — then drill directly into the classes that need refactoring first.',
    project: 'Apache Commons Collections · Java',
    alt: german
      ? 'Apache Commons Collections in der World View, Klassenflächen nach zyklomatischer Komplexität eingefärbt'
      : 'Apache Commons Collections in World View, class surfaces coloured by cyclomatic complexity'
  },
  'eshop-world': {
    file: 'eshop-world.png',
    title: german ? 'Service-Grenzen und Event-Zyklen aufdecken' : 'Uncover service boundaries and event cycles',
    description: german
      ? 'Kombiniere Deployment-Manifeste und Handler-Code zu einer interaktiven Service-Karte — inklusive synchroner HTTP/gRPC-Aufrufe und asynchroner Events.'
      : 'Combine deployment manifests and handler code into one interactive service map — including HTTP/gRPC calls, datastores and asynchronous event cycles.',
    project: 'Microsoft eShop · .NET Aspire',
    alt: german
      ? 'Microsoft eShop Services und Infrastruktur in der ArchGuard Service-Karte mit markiertem Event-Zyklus'
      : 'Microsoft eShop services and infrastructure in the ArchGuard service map with an inferred event cycle'
  },
  graph: {
    file: 'graph.png',
    title: german ? 'Modulgrenzen und Zyklen bis zur Zeile prüfen' : 'Trace module boundaries down to the import line',
    description: german
      ? 'Klappe Pakete auf, fokussiere einzelne Zyklusgruppen und prüfe die konkreten Quellstellen hinter jeder strittigen Abhängigkeit.'
      : 'Expand packages, isolate cycle groups and jump straight to the exact source lines establishing any disputed dependency.',
    project: 'Apache Commons Collections · Java',
    alt: german
      ? 'Abhängigkeitsgraph von Apache Commons Collections in der ArchGuard Desktop-App'
      : "Apache Commons Collections shown in ArchGuard's dependency graph"
  },
  screens: {
    file: 'screens.png',
    title: german ? 'UI-Flows und Zugriffsrechte abgleichen' : 'Connect UI screens, routes and access rules',
    description: german
      ? 'Simuliere anonyme oder angemeldete Rollen über deine Frontend-Routen hinweg und erkenne Abweichungen zwischen UI-Navigation und Backend-Endpunkten.'
      : 'Simulate anonymous or signed-in roles across frontend routes and spot mismatches between UI navigation and backend endpoint permissions.',
    project: 'JHipster · Angular / Spring',
    alt: german
      ? 'JHipster in der ArchGuard Screens-Ansicht mit Navigation und Zugriffsdeklarationen'
      : 'JHipster in ArchGuard Screens view showing navigation paths and declared access rules'
  },
  quality: {
    file: 'quality.png',
    title: german ? 'Refactoring-Kandidaten mit Klassen-Metriken priorisieren' : 'Prioritize reviews with class metrics',
    description: german
      ? 'Vergleiche CBO, RFC, DIT, WMC und LCOM4 in einer Heatmap — sortiert nach Prüfpriorität, mit expliziter Kennzeichnung fehlender Werte.'
      : 'Compare CBO, RFC, DIT, WMC and LCOM4 in one prioritized heatmap — with unmeasured values kept visibly distinct from zero.',
    project: 'Apache Commons Collections · Java',
    alt: german
      ? 'ArchGuard Qualitäts-Heatmap mit CBO-, RFC-, DIT-, WMC- und LCOM4-Werten pro Klasse'
      : 'ArchGuard quality heatmap with CBO, RFC, DIT, WMC and LCOM4 values per class'
  },
  matrix: {
    file: 'matrix.png',
    title: german ? 'Dichte Kopplung kompakt in der Matrix bewerten' : 'Read dense coupling in the tree matrix',
    description: german
      ? 'Wo klassische Graphen unübersichtlich werden, macht die Baum-Matrix bidirektionale Kopplung und Zykluscluster sofort lesbar.'
      : 'Where node-link graphs get noisy, the dependency structure matrix makes bidirectional coupling and cycle clusters immediately legible.',
    project: 'Apache Commons Collections · Java',
    alt: german
      ? 'ArchGuard Baum-Matrix mit Paketabhängigkeiten und Zyklusgruppen für Apache Commons Collections'
      : 'ArchGuard tree matrix showing package dependency counts and cycle groups for Apache Commons Collections'
  },
  'eshop-docs': {
    file: 'marketing/eshop-docs.png',
    title: german ? 'arc42-Dokumentation direkt mit dem Code abgleichen' : 'Keep arc42 documentation aligned with code',
    description: german
      ? 'Erzeuge Kontext- und Bausteinsichten direkt aus deiner Codebasis, behalte eigene Entscheidungstexte und exportiere als Markdown, AsciiDoc oder Word.'
      : 'Generate context and building-block views directly from source, preserve hand-written architecture prose and export to Markdown, AsciiDoc or Word.',
    project: 'Microsoft eShop · arc42 Ch. 3',
    alt: german
      ? 'Microsoft eShop Kontextabgrenzung in der ArchGuard arc42-Ansicht'
      : 'Microsoft eShop system context diagram in the ArchGuard desktop app arc42 view'
  },
  'es-filter-stop': {
    file: 'marketing/es-filter-stop.png',
    lightStage: true,
    title: german ? 'Elasticsearch- & OpenSearch-Indizes als UML-Diagramm' : 'Elasticsearch & OpenSearch indices as a live diagram',
    description: german
      ? 'Verfolge Felder, Analyzer-Ketten, Tokenizer, Stoppwort-Filter und lesende/schreibende Dienste rein statisch aus Terraform, JSON/YAML, Spring Data, Python und Client-Code.'
      : 'Trace fields, analyzer chains, tokenizers, stopword filters and reading/writing services statically from Terraform, JSON/YAML, Spring Data, Python and client code.',
    project: 'elastic/examples · Database view',
    alt: german
      ? 'Elasticsearch Index-Diagramm in ArchGuard: Index als UML-Box neben zwei Analyzern und dem gemeinsamen Stoppwort-Filter english_stop_questions'
      : 'Elasticsearch index diagram in ArchGuard showing an index box, two analyzers and the shared english_stop_questions stopword filter'
  }
};

const esViews = {
  filter: {
    file: 'marketing/es-filter-stop.png',
    caption: german
      ? '<strong>Stoppwort-Filter &amp; „Used by“:</strong> Ein Klick auf <code>english_stop_questions</code> zeigt sofort beide abhängigen Analyzer (<code>english_bigrams</code>, <code>english_questions</code>) und die betroffenen Felder.'
      : '<strong>Stopword filter &amp; Used by:</strong> Selecting <code>english_stop_questions</code> immediately shows both analyzers (<code>english_bigrams</code>, <code>english_questions</code>) and every affected field.',
    alt: german
      ? 'Elasticsearch Index-Diagramm: Index-Box mit zwei Analyzern und dem gemeinsamen Stoppwort-Filter english_stop_questions'
      : 'Elasticsearch index diagram showing an index, two analyzers and the shared english_stop_questions stopword filter'
  },
  tokenizer: {
    file: 'marketing/es-tokenizer-pattern.png',
    caption: german
      ? '<strong>Analyzer-Kette &amp; Pattern-Tokenizer:</strong> Verfolge den <code>url</code>-Analyzer direkt bis zum <code>non_word_pattern_tokenizer</code> samt Regex-Pattern und Flags.'
      : '<strong>Analyzer chain &amp; pattern tokenizer:</strong> Follow the <code>url</code> analyzer straight to <code>non_word_pattern_tokenizer</code> with its exact regex pattern and flags.',
    alt: german
      ? 'Der Elasticsearch-Analyzer url mit seinem Pattern-Tokenizer non_word_pattern_tokenizer und dessen Parametern'
      : 'The Elasticsearch url analyzer linked to its non_word_pattern_tokenizer and parameters'
  },
  focus: {
    file: 'marketing/es-field-focus.png',
    caption: german
      ? '<strong>Feld-Fokus:</strong> Ein Klick auf das Feld <code>expansions</code> blendet alles andere ab und zeigt rechts die komplette Index- und Such-Kette Schritt für Schritt.'
      : '<strong>Field focus:</strong> Clicking the <code>expansions</code> field dims unrelated nodes and lists the complete index-time and search-time analyzer chains step by step.',
    alt: german
      ? 'Feld-Fokus auf expansions in ArchGuard: nur die zugehörige Analyse-Kette bleibt hervorgehoben, rechts stehen Index- und Such-Kette'
      : 'Field focus on expansions in ArchGuard highlighting only its analyzer chain with index and search chains on the right'
  }
};

const simViews = {
  before: {
    file: 'marketing/commons-before.png',
    caption: german
      ? '<strong>Ausgangszustand:</strong> Apache Commons Collections enthält 3 Paket-Zyklusgruppen — markiert direkt im Baumgraphen.'
      : '<strong>Before simulation:</strong> Apache Commons Collections contains 3 package cycle groups highlighted in the tree graph.',
    alt: german
      ? 'Vor der Simulation: Apache Commons Collections hat drei Zyklusgruppen.'
      : 'Before simulation: Apache Commons Collections has three cycle groups.'
  },
  after: {
    file: 'marketing/commons-after.png',
    caption: german
      ? '<strong>Nach 1 virtuellem Schnitt:</strong> Zyklusgruppen sinken 3 → 2 (ACD 24.68 → 24.67), ohne eine einzige Quelldatei zu ändern.'
      : '<strong>After 1 virtual cut:</strong> Cycle groups drop 3 → 2 (ACD 24.68 → 24.67) without touching a single source file.',
    alt: german
      ? 'Nach virtuellem Schnitt in Apache Commons Collections: Zwei Zyklusgruppen bleiben, ACD sinkt von 24.68 auf 24.67, Quelldateien bleiben unverändert.'
      : 'After the applied virtual cut in Apache Commons Collections: two cycle groups remain, ACD drops from 24.68 to 24.67, source files are unchanged.'
  }
};

// Hero interactive preview switch
for (const stage of document.querySelectorAll('[data-hero-stage]')) {
  for (const button of stage.querySelectorAll('[data-hero-view]')) {
    button.addEventListener('click', () => {
      const view = heroViews[button.dataset.heroView];
      if (!view) return;
      for (const other of stage.querySelectorAll('[data-hero-view]')) {
        other.setAttribute('aria-pressed', String(other === button));
      }
      const href = new URL(view.file, assetBase).href;
      const img = stage.querySelector('[data-hero-image]');
      const link = stage.querySelector('[data-hero-link]');
      const label = stage.querySelector('[data-hero-label]');
      const caption = stage.querySelector('[data-hero-caption]');
      if (img) { img.src = href; img.alt = view.alt; }
      if (link) link.href = href;
      if (label) label.textContent = view.label;
      if (caption) caption.innerHTML = view.caption;
    });
  }
}

// Product tour gallery
for (const block of document.querySelectorAll('[data-gallery]')) {
  for (const button of block.querySelectorAll('[data-view]')) {
    button.addEventListener('click', () => {
      const view = views[button.dataset.view];
      const part = name => block.querySelector(`[data-gallery-${name}]`);
      if (!view) return;
      for (const other of block.querySelectorAll('[data-view]')) {
        other.setAttribute('aria-pressed', String(other === button));
      }
      const href = new URL(view.file, assetBase).href;
      part('image').src = href;
      part('image').alt = view.alt;
      part('link').href = href;
      part('link').classList.toggle('light-stage', Boolean(view.lightStage));
      part('title').textContent = view.title;
      part('description').textContent = view.description;
      part('project').textContent = view.project;
    });
  }
}

// Interactive Elasticsearch 3-view showcase
for (const stage of document.querySelectorAll('[data-es-stage]')) {
  for (const button of stage.querySelectorAll('[data-es-view]')) {
    button.addEventListener('click', () => {
      const view = esViews[button.dataset.esView];
      if (!view) return;
      for (const other of stage.querySelectorAll('[data-es-view]')) {
        other.setAttribute('aria-pressed', String(other === button));
      }
      const href = new URL(view.file, assetBase).href;
      const img = stage.querySelector('[data-es-image]');
      const link = stage.querySelector('[data-es-link]');
      const caption = stage.querySelector('[data-es-caption]');
      if (img) { img.src = href; img.alt = view.alt; }
      if (link) link.href = href;
      if (caption) caption.innerHTML = view.caption;
    });
  }
}

// Interactive refactoring simulation Before / After toggle
for (const stage of document.querySelectorAll('[data-sim-stage]')) {
  for (const button of stage.querySelectorAll('[data-sim-view]')) {
    button.addEventListener('click', () => {
      const view = simViews[button.dataset.simView];
      if (!view) return;
      for (const other of stage.querySelectorAll('[data-sim-view]')) {
        other.setAttribute('aria-pressed', String(other === button));
      }
      const href = new URL(view.file, assetBase).href;
      const img = stage.querySelector('[data-sim-image]');
      const link = stage.querySelector('[data-sim-link]');
      const caption = stage.querySelector('[data-sim-caption]');
      if (img) { img.src = href; img.alt = view.alt; }
      if (link) link.href = href;
      if (caption) caption.innerHTML = view.caption;
    });
  }
}

// Quickstart OS switch: shows one command set, preselected from the visitor's OS.
for (const group of document.querySelectorAll('.os-tabs')) {
  const box = group.closest('.terminal');
  const buttons = [...group.querySelectorAll('button')];
  const show = os => {
    for (const b of buttons) b.setAttribute('aria-pressed', String(b.dataset.os === os));
    for (const pre of box.querySelectorAll('pre[data-os]')) pre.hidden = pre.dataset.os !== os;
  };
  for (const b of buttons) b.addEventListener('click', () => show(b.dataset.os));
  if (/Windows/.test(navigator.userAgent)) show('windows');
}

// Copy buttons for .code, .hero-install, and .terminal blocks
let statusTimeout;
for (const button of document.querySelectorAll('.copy')) {
  button.addEventListener('click', async () => {
    const container = button.closest('.code, .terminal');
    if (!container) return;
    const code = container.querySelector('pre:not([hidden]) code');
    if (!code) return;
    const text = code.innerText.trim();
    let status = document.getElementById('copy-status');
    if (!status) {
      status = document.createElement('div');
      status.id = 'copy-status';
      status.setAttribute('role', 'status');
      status.setAttribute('aria-live', 'polite');
      document.body.append(status);
    }
    const originalLabel = button.textContent;
    try {
      await navigator.clipboard.writeText(text);
      status.textContent = german ? 'Befehl kopiert.' : 'Command copied.';
      button.textContent = german ? 'Kopiert ✓' : 'Copied ✓';
      setTimeout(() => { button.textContent = originalLabel; }, 1800);
    } catch {
      const range = document.createRange();
      range.selectNodeContents(code);
      const selection = window.getSelection();
      selection.removeAllRanges();
      selection.addRange(range);
      status.textContent = german
        ? 'Befehl markiert. Mit Strg+C oder ⌘C kopieren.'
        : 'Command selected. Press Ctrl+C or ⌘C to copy.';
    }
    clearTimeout(statusTimeout);
    statusTimeout = setTimeout(() => { status.textContent = ''; }, 3500);
  });
}

// On narrow screens tables stack into one block per row; each cell names its column.
for (const table of document.querySelectorAll('.table-wrap table')) {
  const heads = [...table.querySelectorAll('thead th')].map(th => th.textContent.trim());
  for (const row of table.querySelectorAll('tbody tr')) {
    [...row.children].forEach((cell, i) => {
      if (i && heads[i]) cell.dataset.label = heads[i];
    });
  }
  table.classList.add('stackable');
}
