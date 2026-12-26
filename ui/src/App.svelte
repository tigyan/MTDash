<script lang="ts">
  import Traffic from "./Traffic.svelte";
  import Setup from "./Setup.svelte";
  import "@fontsource-variable/manrope";
  import { onMount } from "svelte";
  import {
    Activity,
    Router,
    Globe,
    Server,
    Network,
    History,
    LayoutDashboard,
    Sun,
    Moon,
    Monitor,
    Search,
    Radio,
    Settings,
    ArrowRightLeft,
  } from "@lucide/svelte";
  import * as E from "echarts";
  let en = $state(false),
    light = $state(false),
    page = $state(0),
    span = $state(3600),
    end = $state(0),
    at = $state(0),
    name = $state(""),
    key = $state(""),
    locked = $state(false),
    error = $state(false),
    query = $state("");
  let d = $state<any>(null),
    chart = $state<HTMLDivElement>(),
    seq = 0;
  const tr = (a: string, b: string) => (en ? b : a);
  const time = (x: number) =>
    new Date(x * 1000).toLocaleString(en ? "en-GB" : "ru-RU", {
      day: "numeric",
      month: "short",
      hour: "2-digit",
      minute: "2-digit",
      second: "2-digit",
    });
  const fmt = (x: number) => (x == null ? "—" : x.toFixed(1));
  let n = $derived(d?.nodes[name] ?? {}),
    h = $derived<any[]>(d?.history ?? []);
  let totals = $derived(h.reduce((a, r) => [a[0] + r[4], a[1] + r[5]], [0, 0]));
  let pages = $derived([
    tr("Обзор", "Overview"),
    tr("Сеть", "Network"),
    tr("Устройства", "Devices"),
    tr("События", "Events"),
    tr("Настройка", "Setup"),
    tr("Трафик", "Traffic"),
  ]);
  let epoch = Math.floor(Date.now() / 1000);
  function demo() {
    const nodes: any = {
      MikroTik: {
        kind: "router",
        ms: 2.4,
        model: "hAP ax³",
        version: "7.19",
        cpu: 12,
        uptime: "18d 04:22",
        rx: 128.4,
        tx: 24.7,
        interfaces: [
          { name: "ether1", running: true },
          { name: "bridge", running: true },
        ],
        clients: {
          DHCP: ["MacBook", "Pixel", "Studio TV", "HomePod", "NAS"].map(
            (host, i) => ({
              "host-name": host,
              address: "192.168.88." + (i + 10),
              status: "bound",
            }),
          ),
        },
      },
      Cloudflare: { kind: "tcp", ms: 14.2 },
      DNS: { kind: "dns", ms: 8.1 },
      NAS: { kind: "tcp", ms: 1.6 },
    };
    const selected = name || "MikroTik";
    const events = [
      ["Cloudflare", epoch - 940, epoch - 888],
      ["DNS", epoch - 2840, epoch - 2810],
    ];
    const history = Array.from({ length: 360 }, (_, i) => {
      const t =
          (end || Math.floor(Date.now() / 1000)) - ((359 - i) * span) / 360,
        x = (t * 360) / span;
      const bad = events.some(
        ([k, a, b]) => selected === k && t >= Number(a) && t <= Number(b),
      );
      const wave = Math.abs(
        Math.sin(x * 0.038) +
          0.55 * Math.cos(x * 0.113) +
          0.26 * Math.sin(x * 1.52),
      );
      return [
        t,
        bad ? null : nodes[selected].ms * (0.7 + wave * 0.5),
        selected === "MikroTik" ? 34 + wave * 68 : null,
        selected === "MikroTik" ? 8 + wave * 14 : null,
        bad ? 0 : 1,
        1,
      ];
    });
    const evidence = Object.fromEntries(
      Object.keys(nodes).map((k) => [
        k,
        [-60, 0, 60].map((offset) => {
          const total = 12;
          let ok = 0;
          for (let i = 0; i < total; i++) {
            const t = at + offset + i * 5;
            if (
              !events.some(
                ([key, start, stop]) =>
                  key === k && t >= Number(start) && t < Number(stop),
              )
            )
              ok++;
          }
          return { ok, total, ms: ok ? nodes[k].ms : null };
        }),
      ]),
    );
    return {
      nodes,
      history,
      evidence: at ? evidence : null,
      name: selected,
      events,
      demo: true,
    };
  }
  async function load() {
    const id = ++seq;
    try {
      const r = await fetch(
        "/api/dashboard?" +
          new URLSearchParams({
            name,
            span: String(span),
            at: String(at),
            ...(end ? { end: String(end) } : {}),
          }),
        { headers: { Authorization: "Bearer " + key } },
      );
      if (id !== seq) return;
      if (r.status === 401) {
        locked = true;
        return;
      }
      const v = await r.json();
      if (id !== seq) return;
      d = v.demo ? demo() : v;
      name = d.name;
      locked = false;
      error = false;
    } catch {
      error = true;
    }
  }
  onMount(() => {
    load();
    const timer = setInterval(load, 5000);
    return () => clearInterval(timer);
  });
  $effect(() => {
    if (!chart) return;
    const c = E.init(chart),
      ro = new ResizeObserver(() => c.resize());
    ro.observe(chart);
    const rows = h,
      traffic = rows.some((r) => r[2] != null);
    const lines = traffic ? [2, 3, 1] : [1];
    const colors = ["", "#ad98fc", "#499eff", "#23c9b0"];
    const labels = ["", tr("Задержка", "Latency") + " ms", "↓ Mbps", "↑ Mbps"];
    const points: any[] = [];
    rows.forEach((r, i) => {
      if (
        i &&
        r[0] - rows[i - 1][0] > Math.max(n.seconds || 5, span / 720) * 2.5 &&
        !d.demo
      )
        points.push([r[0] - 1, null, null, null]);
      points.push(r);
    });
    c.setOption({
      animation: false,
      grid: { left: 43, right: 45, top: 15, bottom: 56 },
      tooltip: { trigger: "axis", renderMode: "richText" },
      xAxis: {
        type: "time",
        axisLabel: { color: "#8796ab", hideOverlap: true },
      },
      yAxis: [0, 1].map((i) => ({
        type: "value",
        show: !i || traffic,
        axisLabel: { color: "#8796ab" },
        splitLine: { show: !i, lineStyle: { color: "#8496ab26" } },
      })),
      dataZoom: [
        { type: "inside", zoomOnMouseWheel: "ctrl" },
        {
          height: 14,
          bottom: 5,
          borderColor: "transparent",
          showDetail: false,
        },
      ],
      series: lines.map((j) => ({
        type: "line",
        name: labels[j],
        yAxisIndex: j === 1 && traffic ? 1 : 0,
        showSymbol: false,
        color: colors[j],
        lineStyle: { width: 1.7 },
        areaStyle: {
          color: new E.graphic.LinearGradient(0, 0, 0, 1, [
            { offset: 0, color: colors[j] + "55" },
            { offset: 1, color: colors[j] + "00" },
          ]),
        },
        data: points.map((r) => [
          r[0] * 1000,
          r[j] == null ? null : +fmt(r[j]),
        ]),
      })),
    });
    return () => {
      ro.disconnect();
      c.dispose();
    };
  });
  function mean(column: number) {
    const values = h.map((row) => row[column]).filter((v) => v != null);
    return values.length
      ? values.reduce((sum, v) => sum + v, 0) / values.length
      : null;
  }
  function hint(code: string) {
    const tips: Record<string, string> = {
      auth: tr(
        "Проверьте логин, пароль, права read и rest-api и разрешённые адреса.",
        "Check credentials, read and rest-api permissions and allowed addresses.",
      ),
      path: tr(
        "REST не найден. Проверьте версию RouterOS и порт www-ssl.",
        "REST not found. Check RouterOS version and www-ssl port.",
      ),
      connect: tr(
        "Проверьте адрес, доступность www-ssl и сертификат TLS.",
        "Check host, www-ssl availability and TLS certificate.",
      ),
      timeout: tr("Истекло время проверки.", "Probe timed out."),
      wan: tr(
        "Интерфейс WAN не найден. Сверьте имя в разделе Сеть.",
        "WAN interface not found. Check its name under Network.",
      ),
      interfaces: tr(
        "Не удалось прочитать интерфейсы.",
        "Could not read interfaces.",
      ),
      format: tr(
        "Получен неожиданный ответ RouterOS.",
        "Unexpected RouterOS response.",
      ),
    };
    return (
      tips[code] ??
      tr("Ошибка HTTP при запросе RouterOS.", "RouterOS HTTP error.")
    );
  }
  function select(k: string) {
    name = k;
    page = 0;
    load();
  }
</script>

<div class={["shell", { light }]}>
  <aside>
    <strong><Activity color="#499eff" size={30} />MTDash</strong>
    {#each [0, 5, 1, 2, 3, 4] as i}
      {const label = $derived(pages[i])}
      {const Icon = $derived(
        [LayoutDashboard, Network, Monitor, History, Settings, ArrowRightLeft][
          i
        ],
      )}
      <button class={{ active: page === i }} onclick={() => (page = i)}>
        <Icon size={19} />{label}
      </button>
    {/each}
  </aside>
  <main>
    <header>
      <h1>{pages[page]}</h1>
      {#if d?.demo}<small>Demo</small>{/if}
      <div class="grow"></div>
      <button onclick={() => (en = !en)}>{en ? "RU" : "EN"}</button>
      <button aria-label="Theme" onclick={() => (light = !light)}>
        {#if light}<Moon />{:else}<Sun />{/if}
      </button>
    </header>
    {#if error}<p class="bad">
        {tr("Нет связи с MTDash", "MTDash offline")}
      </p>{/if}
    {#if locked}<form
        onsubmit={(e) => {
          e.preventDefault();
          load();
        }}
      >
        <input type="password" placeholder="MT_KEY" bind:value={key} /><button>
          {tr("Войти", "Sign in")}
        </button>
      </form>
    {:else if d}
      {#if page === 5}<Traffic {en} data={d} token={key} />{/if}
      <div hidden={page !== 4}><Setup {en} /></div>
      {#if page < 2}
        {#each Object.keys(d.nodes) as k}
          {const issue = $derived(d.nodes[k].issue)}
          {#if issue}<p class="bad"><b>{k}</b> · {hint(issue)}</p>{/if}
        {/each}
      {/if}
      {#if page < 2}
        <header>
          <h2>{tr("Состояние сети", "Network health")}</h2>
          <div class="grow"></div>
          <button class="active" onclick={() => (page = 5)}>
            <ArrowRightLeft size={16} />{tr(
              "Куда идёт трафик",
              "Traffic destinations",
            )}
          </button>
        </header>
        {#if page === 1}<p>
            {tr(
              "Линии показывают проверки с сервера MTDash. Выберите цель для просмотра истории.",
              "Lines show probes from MTDash. Select a target to see its history.",
            )}
          </p>{/if}
        <div class={{ map: page === 1 }}>
          {#if page === 1}<strong><Server /> MTDash</strong>{/if}
          <div class="nodes">
            {#each Object.keys(d.nodes) as k}
              {const v = $derived(d.nodes[k])}
              {const Icon = $derived(
                v.kind === "router"
                  ? Router
                  : v.kind === "dns"
                    ? Radio
                    : k === "NAS"
                      ? Server
                      : Globe,
              )}
              {const stale = $derived(
                !d.demo && Date.now() / 1000 - v.time > v.seconds * 2 + 5,
              )}
              <button class={{ active: name === k }} onclick={() => select(k)}>
                <Icon size={24} />
                <div>
                  <b>{k}</b><br /><span
                    class={{ bad: v.down || stale || v.ms == null }}
                  >
                    {stale ? "—" : v.down ? "Offline" : fmt(v.ms) + " ms"}
                  </span>
                </div>
              </button>
            {/each}
          </div>
        </div>
      {/if}
      {#if page === 0 && at && d.evidence}
        <section>
          <h2>{tr("Начало сбоя", "Incident onset")} · {time(at)}</h2>
          <p>
            {tr(
              "Успешные проверки / всего за минуту. Прочерк означает отсутствие данных.",
              "Successful checks / attempts per minute. A dash means no data.",
            )}
          </p>
          <div class="bins">
            <small>{tr("Цель", "Target")}</small><small>−60 … 0 s</small><small>
              0 … 60 s
            </small><small>60 … 120 s</small>
          </div>
          {#each Object.keys(d.evidence) as k}
            <button
              class={["bins", { active: k === name }]}
              onclick={() => select(k)}
            >
              <b>{k}</b>
              {#each d.evidence[k] as bin}
                {#if bin}<span class={{ miss: bin.ok < bin.total }}>
                    {bin.ok}/{bin.total}<small>{fmt(bin.ms)} ms</small>
                  </span>{:else}<span>—</span>{/if}
              {/each}
            </button>
          {/each}
        </section>
      {/if}
      {#if page === 0}
        <section>
          <header>
            <h2>{name}</h2>
            <div class="grow"></div>
            {#each [3600, 21600, 86400, 604800, 2592000] as s, i}<button
                class={{ active: span === s }}
                onclick={() => {
                  span = s;
                  load();
                }}
              >
                {(en
                  ? ["1h", "6h", "24h", "7d", "30d"]
                  : ["1ч", "6ч", "24ч", "7д", "30д"])[i]}
              </button>{/each}
          </header>
          {#if end}<button
              class="active"
              onclick={() => {
                end = 0;
                at = 0;
                load();
              }}
            >
              × {tr("Вернуться к текущему времени", "Back to live")}
            </button>{/if}
          {#if at}<p>
              {tr(
                "Средние значения по точкам графика",
                "Averages across chart points",
              )}
            </p>{/if}
          <div class="metrics">
            {#each [[tr("Приём", "Download"), at ? mean(2) : n.rx, "Mbps", "#499eff"], [tr("Отдача", "Upload"), at ? mean(3) : n.tx, "Mbps", "#23c9b0"], [tr("Задержка", "Latency"), at ? mean(1) : n.ms, "ms", "#ad98fc"], [tr("Успешные проверки", "Successful probes"), totals[1] ? (100 * totals[0]) / totals[1] : null, "%", ""]] as m, i}
              {#if i > 1 || n.kind === "router"}<div>
                  <span style:color={m[3]}>{m[0]}</span><strong>
                    {fmt(m[1])} <small>{m[2]}</small>
                  </strong>
                </div>{/if}
            {/each}
          </div>
          {#if h.length}<div class="chart" bind:this={chart}></div>{:else}<p>
              {tr("Нет измерений", "No measurements")}
            </p>{/if}
        </section>
      {:else if page === 1 || page === 2}
        {#if page === 2}<header>
            <Search /><input
              placeholder={tr("Имя, IP или MAC", "Name, IP or MAC")}
              bind:value={query}
            />
          </header>{/if}
        {#each Object.keys(d.nodes) as k}
          {const v = $derived(d.nodes[k])}
          {#if v.kind === "router"}
            <section>
              <h2>{k} · {v.model ?? "—"} · RouterOS {v.version ?? "—"}</h2>
              <p>
                CPU {v.cpu ?? "—"}% · Uptime {v.uptime ?? "—"} · RAM {v.free
                  ? fmt(v.free / 1048576) + " MiB free"
                  : "—"}
              </p>
              {#each Object.entries(page === 1 ? { Interfaces: v.interfaces } : (v.clients ?? {})) as [group, items]}
                <h3>{group}</h3>
                {#each ((items as any[]) ?? []).filter((r) => page === 1 || JSON.stringify(r)
                      .toLowerCase()
                      .includes(query.toLowerCase())) as row}
                  <div class="row">
                    {#each Object.entries(row) as [field, value]}<div>
                        <small>{field}</small><br />{value}
                      </div>{/each}
                  </div>
                {:else}—{/each}
              {/each}
            </section>
          {/if}
        {/each}
      {/if}
      {#if page === 0 || page === 3}
        <h2>{tr("Последние события", "Recent events")}</h2>
        {#each d.events.slice(0, page ? 200 : 4) as e}
          <button
            class="event"
            onclick={() => {
              span = 3600;
              d.evidence = null;
              at = e[1];
              end = at + 1800;
              select(e[0]);
            }}
          >
            <Activity color={e[2] ? "#23c9b0" : "#f47078"} /><b>{e[0]}</b>{e[2]
              ? tr("Связь восстановлена", "Recovered")
              : "Offline"}
            <div class="grow"></div>
            {time(e[1])} · {e[2] ? e[2] - e[1] + " s" : "…"}
          </button>
        {:else}<p>{tr("Сбоев пока нет", "No incidents recorded")}</p>{/each}
      {/if}
    {/if}
  </main>
</div>
