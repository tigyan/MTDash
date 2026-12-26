<script lang="ts">
  import { onMount } from "svelte";
  import { Pause, Play, ArrowRightLeft } from "@lucide/svelte";
  let { en, data, token }: { en: boolean; data: any; token: string } = $props();
  const tr = (a: string, b: string) => (en ? b : a);
  type Flow = {
    src: string;
    dst: string;
    protocol: string;
    port: string;
    out: number;
    back: number;
    n: number;
  };
  type Snapshot = {
    time: number;
    items: Flow[];
    count: number;
    skipped: number;
    issue?: string;
  };
  let previous = $state<Record<string, Snapshot>>({});
  let snapshots = $state<Record<string, Snapshot>>({}),
    router = $state(""),
    paused = $state(false),
    failed = $state(false),
    filter = $state(""),
    direction = $state(0),
    focus = $state(""),
    hover = $state("");
  const colors = [
    "#5aaaff",
    "#31cbb3",
    "#a693ff",
    "#ffae62",
    "#ed83b3",
    "#9ccb68",
  ];
  const rate = (v: number) =>
    v >= 1e6
      ? (v / 1e6).toFixed(2) + " Mbps"
      : v >= 1e3
        ? (v / 1e3).toFixed(1) + " kbps"
        : v + " bps";
  function demo() {
    const shift = Math.floor(Date.now() / 10000) % 2 ? 6 : 0;
    const items: Flow[] = [
      [12, 1, 443, 1.3, 62.4 - shift],
      [10, 2, 443, 5.4, 32.5 + shift],
      [14, 3, 443, 16.3, 1.5],
      [11, 1, 443, 1.2, 15.2],
      [10, 4, 22, 0.45, 10.5],
      [13, 5, 443, 0.05, 6.3],
    ].map(([src, dst, port, out, back], i) => ({
      src: "192.168.88." + src,
      dst: "203.0.113." + dst,
      port: String(port),
      protocol: i === 0 ? "udp" : "tcp",
      out: Math.round(out * 1e6),
      back: Math.round(back * 1e6),
      n: i + 1,
    }));
    return {
      MikroTik: {
        time: Math.floor(Date.now() / 10000) * 10,
        items,
        count: items.length,
        skipped: 0,
      },
    };
  }
  onMount(() => {
    let busy = false;
    async function refresh() {
      if (busy || paused) return;
      busy = true;
      try {
        let next;
        if (data.demo) next = demo();
        else {
          const res = await fetch("/api/dashboard?flows=1", {
            headers: { Authorization: "Bearer " + token },
            cache: "no-store",
          });
          if (!res.ok) throw Error();
          next = (await res.json()).flows;
        }
        if (!paused) {
          for (const key of Object.keys(next ?? {})) {
            if (snapshots[key] && next[key].time !== snapshots[key].time)
              previous[key] = snapshots[key];
          }
          snapshots = next ?? {};
          if (!(router in snapshots)) router = Object.keys(snapshots)[0] ?? "";
          failed = false;
        }
      } catch {
        failed = true;
      } finally {
        busy = false;
      }
    }
    refresh();
    const timer = setInterval(refresh, 5000);
    return () => clearInterval(timer);
  });
  const client = (ip: string) =>
    data.nodes[router]?.clients?.DHCP?.find(
      (r: any) => r.address === ip && r.status === "bound",
    )?.["host-name"] || ip;
  const destination = (ip: string) =>
    data.demo
      ? ["", "Video CDN", "Cloud", "Backup", "Git", "Audio"][
          Number(ip.split(".").pop())
        ] || ip
      : ip;
  const weight = (f: Flow) =>
    direction === 1 ? f.out : direction === 2 ? f.back : f.out + f.back;
  let snap = $derived(snapshots[router]);
  let rows = $derived(
    (snap?.items ?? [])
      .filter(
        (f) =>
          (!focus || f.src === focus || f.dst === focus) &&
          [f.src, client(f.src), f.dst, destination(f.dst), f.protocol, f.port]
            .join(" ")
            .toLowerCase()
            .includes(filter.toLowerCase()) &&
          weight(f) > 0,
      )
      .sort((a, b) => weight(b) - weight(a)),
  );
  let total = $derived(rows.reduce((s, f) => s + weight(f), 0));
  let links = $derived.by(() => {
    const pairs = new Map<string, Flow>();
    for (const f of rows) {
      const id = f.src + ">" + f.dst;
      const pair = pairs.get(id);
      if (pair) {
        pair.out += f.out;
        pair.back += f.back;
      } else pairs.set(id, { ...f });
    }
    return [...pairs.values()].sort((a, b) => weight(b) - weight(a));
  });
  let top = $derived(links.slice(0, 8));
  let jump = $derived.by(() => {
    const old = previous[router];
    if (
      !old?.items ||
      !snap?.items ||
      old.count > 100 ||
      snap.count > 100 ||
      old.skipped ||
      snap.skipped ||
      snap.time - old.time > 30
    )
      return;
    let best: { flow: Flow; delta: number } | undefined;
    for (const f of rows) {
      const before = old.items.find(
        (x) =>
          x.src === f.src &&
          x.dst === f.dst &&
          x.port === f.port &&
          x.protocol === f.protocol,
      );
      const delta = weight(f) - (before ? weight(before) : 0);
      if (delta > 0 && (!best || delta > best.delta)) best = { flow: f, delta };
    }
    return best;
  });
  let left = $derived([...new Set(top.map((f) => f.src))]),
    right = $derived([...new Set(top.map((f) => f.dst))]);
  let height = $derived(
    Math.max(180, Math.max(left.length, right.length) * 58),
  );
  const pos = (list: string[], ip: string) =>
    (height * (list.indexOf(ip) + 0.5)) / list.length;
</script>

<header>
  <h2>{tr("Куда идёт трафик", "Traffic destinations")}</h2>
  <div class="grow"></div>
  {#each Object.keys(snapshots) as k}<button
      class={{ active: k === router }}
      onclick={() => {
        router = k;
        focus = "";
        filter = "";
      }}
    >
      {k}
    </button>{/each}
  {#if snap}<button onclick={() => (paused = !paused)}>
      {#if paused}<Play size={16} />{tr("Продолжить", "Resume")}{:else}<Pause
          size={16}
        />{tr("Пауза", "Pause")}{/if}
    </button>{/if}
</header>
{#if failed}<p class="bad">
    {tr(
      "Нет связи с MTDash. Данные не обновляются.",
      "Disconnected. Data is stale.",
    )}
  </p>{/if}
{#if !snap}<p>
    {tr(
      'Включите «Соединения IPv4» в настройке роутера или добавьте "flows": true в targets.json. После перезапуска дождитесь первого опроса.',
      'Enable IPv4 connections in Setup or add "flows": true in targets.json. Restart and wait for the first poll.',
    )}
  </p>
{:else if snap.issue}<p class="bad">
    RouterOS · {snap.issue} · {tr(
      "Не удалось получить таблицу соединений. Проверьте доступ к /ip/firewall/connection.",
      "Check access to /ip/firewall/connection.",
    )}
  </p>
{:else}
  <section>
    <header>
      <strong>{rate(total)}</strong><small>
        {tr("в выборке", "in selection")} · {new Date(
          snap.time * 1000,
        ).toLocaleTimeString()}
      </small>
      <div class="grow"></div>
      {#each [tr("Оба направления", "Both"), tr("К цели", "To target"), tr("Ответ", "Reply")] as label, i}<button
          class={{ active: direction === i }}
          onclick={() => (direction = i)}
        >
          {label}
        </button>{/each}
    </header>
    {#if jump}<button class="active" onclick={() => (focus = jump!.flow.dst)}>
        {tr("Наибольший рост", "Largest increase")} · {client(jump.flow.src)} → {jump
          .flow.dst} · +{rate(jump.delta)}
      </button>{/if}
    {#if focus}<button class="active" onclick={() => (focus = "")}>
        {focus} ×
      </button>{/if}
    {#if top.length}
      <div class="ends">
        <span>{tr("Инициатор", "Initiator")}</span><ArrowRightLeft
          size={16}
        /><span>{tr("Назначение", "Destination")}</span>
      </div>
      <div class="diagram" style:height={height + "px"}>
        {#each [left, right] as side, j}
          <div class="side">
            {#each side as ip}
              <button
                onmouseenter={() => (hover = ip)}
                onmouseleave={() => (hover = "")}
                onclick={() => {
                  focus = focus === ip ? "" : ip;
                  hover = "";
                }}
                style:border-color={j
                  ? "var(--line)"
                  : colors[left.indexOf(ip) % 6]}
              >
                <b>{j ? destination(ip) : client(ip)}</b><small>
                  {rate(
                    top
                      .filter((f) => (j ? f.dst === ip : f.src === ip))
                      .reduce((s, f) => s + weight(f), 0),
                  )}
                </small>
              </button>
            {/each}
          </div>
          {#if !j}
            <svg
              viewBox={"0 0 500 " + height}
              preserveAspectRatio="none"
              aria-hidden="true"
            >
              {#each top as f}
                {const a = $derived(pos(left, f.src))}
                {const b = $derived(pos(right, f.dst))}
                {const path = $derived(
                  "M0 " + a + " C215 " + a + " 285 " + b + " 500 " + b,
                )}
                <path
                  d={path}
                  fill="none"
                  stroke={colors[left.indexOf(f.src) % 6]}
                  stroke-opacity={hover && ![f.src, f.dst].includes(hover)
                    ? 0.09
                    : 0.63}
                  stroke-width={3 + (31 * weight(f)) / weight(top[0])}
                />
              {/each}
            </svg>
          {/if}
        {/each}
      </div>
      <p>
        {tr(
          "Толщина линии показывает скорость. Нажмите на адрес для фильтрации.",
          "Width shows rate. Select an endpoint to filter.",
        )}
        {top.length} / {links.length}
      </p>
    {:else}<p>
        {tr(
          "Активных потоков в выборке нет",
          "No active flows in this selection",
        )}
      </p>{/if}
  </section>
  <header>
    <h2>{tr("Соединения IPv4", "IPv4 connections")}</h2>
    <div class="grow"></div>
    <input
      type="search"
      bind:value={filter}
      placeholder={tr("Имя, IP, порт, протокол", "Name, IP, port, protocol")}
    />
  </header>
  {#each rows as f}
    <div class="connection">
      <button onclick={() => (focus = f.src)}>
        <b>{client(f.src)}</b><small>{f.src}</small>
      </button>
      <button onclick={() => (focus = f.dst)}>
        <b>{f.dst}</b><small>
          {f.protocol.toUpperCase()}
          {f.port} · ×{f.n}
        </small>
      </button>
      <span>→ {rate(f.out)}</span><span>← {rate(f.back)}</span>
    </div>
  {/each}
  <p>
    {tr(
      "Показаны группы активных соединений из таблицы RouterOS. До 100 групп по суммарной скорости. Пропущено записей без скорости",
      "Active RouterOS connections, up to 100 groups by combined rate. Entries missing rates",
    )} · {snap.skipped}.
  </p>
{/if}

<style>
  .ends,
  .diagram {
    display: grid;
    grid-template-columns: 30% 40% 30%;
    text-align: center;
    align-items: center;
  }
  .ends {
    margin: 28px 0 10px;
    color: var(--dim);
    font-size: 12px;
    justify-items: center;
  }
  .side {
    height: 100%;
    display: flex;
    flex-direction: column;
    justify-content: space-around;
    min-width: 0;
  }
  .side button,
  .connection button {
    display: block;
    min-width: 0;
    border-left: 3px solid;
    text-align: left;
    background: var(--bg);
    padding: 5px 10px;
  }
  .side button:last-child {
    margin-bottom: 0;
  }
  .side button:hover,
  .connection button:hover {
    background: #499eff25;
  }
  b,
  small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .diagram svg {
    width: 100%;
    height: 100%;
    min-width: 0;
  }
  .connection {
    display: grid;
    grid-template-columns: 1fr 1fr 0.8fr 0.8fr;
    align-items: center;
    border-bottom: 1px solid var(--line);
    padding: 8px 0;
  }
  .connection button {
    border: none;
  }
  .connection span {
    color: var(--blue);
    text-align: right;
  }
  .connection span:last-child {
    color: #23ba9a;
  }
  @media (max-width: 700px) {
    .diagram,
    .ends {
      grid-template-columns: 39% 22% 39%;
      font-size: 11px;
    }
    .side button {
      padding: 6px 3px;
    }
    .connection {
      grid-template-columns: 1fr 1fr;
    }
    .connection span {
      text-align: left;
      padding-left: 9px;
      font-size: 12px;
    }
    small {
      font-size: 10px;
    }
  }
</style>
