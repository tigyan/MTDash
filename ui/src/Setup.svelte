<script lang="ts">
  import { Download, Plus, Trash2 } from "@lucide/svelte";
  let { en }: { en: boolean } = $props();
  const tr = (a: string, b: string) => (en ? b : a);
  let counter = 0;
  function target(kind: string) {
    const router = kind === "router";
    const id = router ? ++counter : 0;
    return {
      kind,
      name: router ? "MikroTik " + id : "",
      host: "",
      seconds: kind === "dns" ? 30 : 5,
      user: "mtdash",
      wan: "ether1",
      flows: false,
      password_env: id === 1 ? "ROUTER_PASSWORD" : "ROUTER_" + id + "_PASSWORD",
    };
  }
  let targets = $state([target("router")]),
    preview = $state(false);
  let config = $derived(
    targets.map((t) => ({
      name: t.name.trim(),
      kind: t.kind,
      host: t.host.trim(),
      seconds: t.seconds,
      ...(t.kind === "router"
        ? {
            wan: t.wan.trim(),
            flows: t.flows,
            user: t.user.trim(),
            password_env: t.password_env,
          }
        : {}),
    })),
  );
  let invalid = $derived(
    config.findIndex((t, i) => {
      if (
        !t.name ||
        config.some((x, j) => i !== j && x.name === t.name) ||
        !Number.isInteger(t.seconds) ||
        t.seconds < 5 ||
        t.seconds > 3600
      )
        return true;
      if (t.kind === "router" && (!t.user || !t.wan)) return true;
      const m = t.host.match(
        /^([a-zA-Z0-9._-]+|\[[0-9a-fA-F:]+\])(?::([0-9]{1,5}))?$/,
      );
      if (
        !m ||
        (t.kind === "tcp" && !m[2]) ||
        (t.kind === "dns" && (m[2] || m[1].startsWith("["))) ||
        (m[2] && (+m[2] < 1 || +m[2] > 65535))
      )
        return true;
      try {
        new URL("https://" + t.host);
      } catch {
        return true;
      }
      return false;
    }),
  );
  let file = $derived(JSON.stringify(config, null, 2));
</script>

<section>
  <header>
    <h2>{tr("Новая конфигурация", "New configuration")}</h2>
    <div class="grow"></div>
    <small>{preview ? 2 : 1} / 2</small>
  </header>
  <p>
    {tr(
      "Черновик хранится в этой вкладке до перезагрузки. Пароли остаются на сервере.",
      "The draft stays in this tab until reload. Passwords stay on the server.",
    )}
  </p>
  {#if !preview}
    <p>
      {tr(
        "На RouterOS 7 включите www-ssl. Создайте пользователя с правами read и rest-api и ограничьте доступ адресом сервера MTDash.",
        "Enable www-ssl on RouterOS 7. Create a user with read and rest-api permissions and restrict access to the MTDash host.",
      )}
    </p>
    {#each targets as t, i}
      <fieldset>
        <legend>
          {i + 1} · {t.kind === "router" ? "MikroTik" : t.kind.toUpperCase()}
        </legend>
        <div class="fields">
          <label>
            {tr("Уникальное имя", "Unique name")}<input bind:value={t.name} />
          </label>
          <label>
            {t.kind === "tcp"
              ? tr("Адрес и порт", "Host and port")
              : tr("Адрес без протокола", "Host without scheme")}<input
              bind:value={t.host}
              placeholder={t.kind === "tcp"
                ? "nas.home.arpa:443"
                : t.kind === "router"
                  ? "router.home.arpa"
                  : "example.org"}
            />
          </label>
          <label>
            {tr("Интервал, с", "Interval, s")}<input
              type="number"
              min="5"
              max="3600"
              bind:value={t.seconds}
            />
          </label>
          {#if t.kind === "router"}
            <label>
              {tr("Пользователь", "User")}<input bind:value={t.user} />
            </label>
            <label>WAN<input bind:value={t.wan} /></label>
            <label>
              <input
                type="checkbox"
                style="display:inline;width:auto"
                bind:checked={t.flows}
              />
              {tr("Соединения IPv4", "IPv4 connections")}
              <small>
                {tr(
                  "Адреса и скорости в памяти, опрос каждые 10 с",
                  "In-memory addresses and rates, polled every 10 s",
                )}
              </small>
            </label>
            <small>
              {tr("Переменная пароля", "Password variable")}<br
              />{t.password_env}
            </small>
          {/if}
        </div>
        {#if targets.length > 1}<button onclick={() => targets.splice(i, 1)}>
            <Trash2 size={15} />{tr("Удалить", "Remove")}
          </button>{/if}
      </fieldset>
    {/each}
    <header>
      {#each ["router", "tcp", "dns", "https"] as kind}<button
          onclick={() => targets.push(target(kind))}
        >
          <Plus size={16} />{kind === "router"
            ? "MikroTik"
            : kind.toUpperCase()}
        </button>{/each}
    </header>
    {#if invalid >= 0}<p role="status">
        {tr("Проверьте цель", "Check target")} №{invalid + 1}. {tr(
          "Укажите уникальное имя, адрес и интервал от 5 до 3600 секунд. TCP требует порт.",
          "Use a unique name, a host and an interval of 5–3600 seconds. TCP requires a port.",
        )}
      </p>{/if}
    <button
      class="active"
      disabled={invalid >= 0}
      onclick={() => (preview = true)}
    >
      {tr("Проверить конфигурацию", "Review configuration")}
    </button>
  {:else}
    <pre>{file}</pre>
    <header>
      <button onclick={() => (preview = false)}>
        {tr("Изменить", "Edit")}
      </button>
      <a
        download="targets.json"
        href={"data:application/json;charset=utf-8," + encodeURIComponent(file)}
      >
        <Download size={18} /> targets.json
      </a>
    </header>
    <h3>Docker Compose</h3>
    <ol>
      <li>
        {tr(
          "Сохраните файл как config/targets.json. Сохраните копию предыдущего файла перед заменой.",
          "Save as config/targets.json. Back up any existing file first.",
        )}
      </li>
      <li>
        {tr(
          "Создайте .env из .env.example. Задайте MT_KEY командой openssl rand -hex 32 и заполните переменные паролей.",
          "Create .env from .env.example. Generate MT_KEY using openssl rand -hex 32 and set the password variables.",
        )}
      </li>
      {#each config as t}{#if t.password_env}<code>
            {t.name} · {t.password_env}
          </code><br />{/if}{/each}
      <li>
        {tr(
          "Для собственного центра сертификации задайте MT_CA=/config/router.pem и положите публичный сертификат в config/router.pem.",
          "For a private CA set MT_CA=/config/router.pem and put its public certificate in config/router.pem.",
        )}
      </li>
      <li>
        {tr(
          "Примените настройки на сервере и обновите страницу.",
          "Apply on the server and reload this page.",
        )}
      </li>
    </ol>
    <pre>docker compose up -d --force-recreate</pre>
  {/if}
</section>

<style>
  .fields {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 200px), 1fr));
    gap: 16px;
    align-items: center;
  }
  fieldset {
    min-width: 0;
    border: 1px solid var(--line);
    border-radius: 12px;
    padding: 15px;
    margin: 18px 0;
  }
  input {
    display: block;
    width: 100%;
    margin-top: 5px;
    color: var(--fg);
    cursor: text;
  }
  pre {
    overflow: auto;
    background: var(--bg);
    padding: 16px;
    border-radius: 10px;
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  a {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--blue);
  }
  p,
  li {
    line-height: 1.6;
    overflow-wrap: anywhere;
  }
  code,
  small {
    overflow-wrap: anywhere;
  }
</style>
