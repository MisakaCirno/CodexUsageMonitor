(async () => {
  const DIALOG_ID = "codex-usage-subscription-dialog";
  const STATUS_ID = "codex-usage-subscription-capture-status";
  const STATE_KEY = "__codexUsageSubscriptionCapture";
  const endpointPath = "/backend-api/accounts/check/v4-2023-04-27";
  const timezoneOffsetMin = new Date().getTimezoneOffset();
  const endpoint = `${endpointPath}?timezone_offset_min=${encodeURIComponent(timezoneOffsetMin)}`;

  window[STATE_KEY]?.cleanup?.();

  function maskId(value) {
    if (!value) return null;
    const text = String(value);
    if (text.length <= 10) return `${text.slice(0, 3)}...`;
    return `${text.slice(0, 6)}...${text.slice(-4)}`;
  }

  function dateInfo(value) {
    if (!value) return { utc: null, local: null, epoch_ms: null };
    const date = new Date(value);
    if (Number.isNaN(date.getTime())) return { utc: String(value), local: null, epoch_ms: null };
    return {
      utc: String(value),
      local: new Intl.DateTimeFormat(undefined, {
        year: "numeric",
        month: "2-digit",
        day: "2-digit",
        hour: "2-digit",
        minute: "2-digit",
        second: "2-digit",
        hour12: false
      }).format(date),
      epoch_ms: date.getTime()
    };
  }

  function summarizeEntitlement(entitlement = {}) {
    return {
      has_active_subscription: entitlement.has_active_subscription ?? null,
      is_active_subscription_gratis: entitlement.is_active_subscription_gratis ?? null,
      subscription_plan: entitlement.subscription_plan ?? null,
      billing_period: entitlement.billing_period ?? null,
      billing_currency: entitlement.billing_currency ?? null,
      expires_at: dateInfo(entitlement.expires_at),
      renews_at: dateInfo(entitlement.renews_at),
      cancels_at: dateInfo(entitlement.cancels_at),
      is_delinquent: entitlement.is_delinquent ?? null,
      grace_period_end_timestamp: dateInfo(entitlement.grace_period_end_timestamp)
    };
  }

  function summarizeAccountNode(node, accountKey) {
    const account = node?.account ?? {};
    const lastActive = node?.last_active_subscription ?? {};
    return {
      account_key_masked: maskId(accountKey),
      account_id_masked: maskId(account.account_id),
      structure: account.structure ?? node?.structure ?? null,
      plan_type: account.plan_type ?? node?.plan_type ?? null,
      workspace_type: account.workspace_type ?? node?.workspace_type ?? null,
      has_previously_paid_subscription:
        account.has_previously_paid_subscription ?? node?.has_previously_paid_subscription ?? null,
      entitlement: summarizeEntitlement(node?.entitlement),
      last_active_subscription: {
        purchase_origin_platform: lastActive.purchase_origin_platform ?? null,
        will_renew: lastActive.will_renew ?? null,
        cancellation_outcome: lastActive.cancellation_outcome ?? null
      },
      can_access_with_session: node?.can_access_with_session ?? null
    };
  }

  function buildSummary(payload, httpStatus, observedEndpoint, captureSource) {
    const accountMap = payload?.accounts && !Array.isArray(payload.accounts) && typeof payload.accounts === "object"
      ? payload.accounts
      : {};
    const accountEntries = Object.entries(accountMap);
    const defaultKey = payload?.account_ordering?.[0] ?? accountEntries[0]?.[0] ?? "default";
    const defaultNode = accountMap[defaultKey] ?? payload?.default ?? payload?.default_account ?? null;
    const candidates = accountEntries.length
      ? accountEntries
      : Array.isArray(payload?.accounts)
        ? payload.accounts.map((node, index) => [String(index), node])
        : defaultNode
          ? [[defaultKey, defaultNode]]
          : [];
    const seenAccounts = new Set();
    const accounts = [];
    for (const [key, node] of candidates) {
      const identity = node?.account?.account_id
        ?? node?.account_id
        ?? node?.entitlement?.subscription_id
        ?? key;
      if (seenAccounts.has(identity)) continue;
      seenAccounts.add(identity);
      accounts.push(summarizeAccountNode(node, key));
    }

    return {
      checked_at: dateInfo(new Date().toISOString()),
      endpoint: observedEndpoint || endpoint,
      http_status: httpStatus,
      capture_source: captureSource,
      timezone_offset_min: timezoneOffsetMin,
      account_count: accounts.length,
      account_ordering_masked: Array.isArray(payload?.account_ordering)
        ? payload.account_ordering.map(maskId)
        : [],
      default_account: defaultNode ? summarizeAccountNode(defaultNode, defaultKey) : accounts[0] ?? null,
      accounts,
      raw_top_level_keys: payload && typeof payload === "object" ? Object.keys(payload) : []
    };
  }

  function isTargetRequest(value) {
    const rawUrl = typeof value === "string" || value instanceof URL ? String(value) : value?.url;
    if (!rawUrl) return false;
    try {
      return new URL(rawUrl, location.href).pathname.startsWith("/backend-api/accounts/check/");
    } catch {
      return false;
    }
  }

  function accountNodes(payload) {
    if (payload?.accounts && !Array.isArray(payload.accounts) && typeof payload.accounts === "object") {
      return Object.values(payload.accounts).filter((node) => node && typeof node === "object");
    }
    if (Array.isArray(payload?.accounts)) {
      return payload.accounts.filter((node) => node && typeof node === "object");
    }
    const fallback = payload?.default ?? payload?.default_account;
    return fallback && typeof fallback === "object" ? [fallback] : [];
  }

  function isAnonymousGuestFallback(payload) {
    const nodes = accountNodes(payload);
    return nodes.length > 0 && nodes.every((node) => {
      const account = node?.account ?? {};
      const planType = account.plan_type ?? node?.plan_type;
      const hasAccountId = Boolean(account.account_id ?? node?.account_id);
      const hasPaidHistory = account.has_previously_paid_subscription === true
        || node?.has_previously_paid_subscription === true;
      const active = node?.entitlement?.has_active_subscription;
      return !hasAccountId
        && !hasPaidHistory
        && active === false
        && String(planType ?? "").toLowerCase() === "guest";
    });
  }

  function showDialog(title, data) {
    document.getElementById(STATUS_ID)?.remove();
    document.getElementById(DIALOG_ID)?.remove();

    const overlay = document.createElement("div");
    overlay.id = DIALOG_ID;
    overlay.style.cssText = [
      "position:fixed",
      "inset:0",
      "z-index:2147483647",
      "display:grid",
      "place-items:center",
      "background:rgba(15,23,42,.48)",
      "font-family:Segoe UI,Microsoft YaHei,system-ui,sans-serif"
    ].join(";");

    const panel = document.createElement("div");
    panel.style.cssText = [
      "width:min(760px,calc(100vw - 32px))",
      "max-height:calc(100vh - 32px)",
      "display:grid",
      "gap:12px",
      "padding:16px",
      "border-radius:10px",
      "background:#fff",
      "box-shadow:0 24px 80px rgba(15,23,42,.28)",
      "color:#111827"
    ].join(";");

    const header = document.createElement("div");
    header.style.cssText = "display:flex;align-items:center;justify-content:space-between;gap:12px";

    const heading = document.createElement("strong");
    heading.textContent = title;
    heading.style.cssText = "font-size:15px";

    const close = document.createElement("button");
    close.textContent = "关闭";
    close.style.cssText = "height:32px;padding:0 12px;border:1px solid #cbd5e1;border-radius:6px;background:#fff;cursor:pointer";
    close.onclick = () => overlay.remove();

    const textarea = document.createElement("textarea");
    textarea.readOnly = true;
    textarea.value = typeof data === "string" ? data : JSON.stringify(data, null, 2);
    textarea.style.cssText = [
      "width:100%",
      "height:min(560px,calc(100vh - 150px))",
      "resize:vertical",
      "box-sizing:border-box",
      "padding:12px",
      "border:1px solid #cbd5e1",
      "border-radius:8px",
      "background:#0f172a",
      "color:#e5e7eb",
      "font:12px/1.5 Consolas,JetBrains Mono,monospace"
    ].join(";");

    const footer = document.createElement("div");
    footer.style.cssText = "display:flex;justify-content:space-between;gap:12px;align-items:center";

    const note = document.createElement("span");
    note.textContent = "已脱敏：临时会话令牌仅用于同源重发，不会显示、复制或保存认证头、token、cookie。";
    note.style.cssText = "font-size:12px;color:#64748b";

    const copy = document.createElement("button");
    copy.textContent = "复制 JSON";
    copy.style.cssText = "height:32px;padding:0 12px;border:1px solid #2563eb;border-radius:6px;background:#2563eb;color:#fff;cursor:pointer";
    copy.onclick = async () => {
      textarea.select();
      await navigator.clipboard?.writeText(textarea.value).catch(() => document.execCommand("copy"));
      copy.textContent = "已复制";
      setTimeout(() => {
        copy.textContent = "复制 JSON";
      }, 1200);
    };

    header.append(heading, close);
    footer.append(note, copy);
    panel.append(header, textarea, footer);
    overlay.append(panel);
    document.body.append(overlay);
  }

  function showCaptureStatus(message) {
    document.getElementById(STATUS_ID)?.remove();
    const panel = document.createElement("div");
    panel.id = STATUS_ID;
    panel.style.cssText = [
      "position:fixed",
      "right:16px",
      "top:16px",
      "z-index:2147483647",
      "width:min(380px,calc(100vw - 32px))",
      "display:grid",
      "gap:8px",
      "padding:12px",
      "border:1px solid #bfdbfe",
      "border-radius:8px",
      "background:#fff",
      "box-shadow:0 16px 48px rgba(15,23,42,.2)",
      "color:#111827",
      "font-family:Segoe UI,Microsoft YaHei,system-ui,sans-serif",
      "font-size:13px",
      "line-height:1.5"
    ].join(";");

    const title = document.createElement("strong");
    title.textContent = "正在等待订阅请求";
    const body = document.createElement("span");
    body.textContent = message;
    body.style.color = "#475569";
    const stop = document.createElement("button");
    stop.textContent = "停止监听";
    stop.style.cssText = "justify-self:end;height:28px;padding:0 10px;border:1px solid #cbd5e1;border-radius:6px;background:#fff;cursor:pointer";
    stop.onclick = () => window[STATE_KEY]?.cleanup?.();

    panel.append(title, body, stop);
    document.body.append(panel);
  }

  if (!/(^|\.)chatgpt\.com$/i.test(location.hostname)) {
    showDialog("订阅接口检查失败", {
      error: "请先打开 https://chatgpt.com/ 页面，再在该页面的 DevTools Console 中执行这段脚本。",
      current_origin: location.origin
    });
    return;
  }

  const originalFetch = window.fetch;
  const originalXhrOpen = XMLHttpRequest.prototype.open;
  const originalXhrSend = XMLHttpRequest.prototype.send;
  const xhrUrls = new WeakMap();
  let settled = false;

  function cleanup() {
    if (window.fetch === wrappedFetch) window.fetch = originalFetch;
    if (XMLHttpRequest.prototype.open === wrappedXhrOpen) XMLHttpRequest.prototype.open = originalXhrOpen;
    if (XMLHttpRequest.prototype.send === wrappedXhrSend) XMLHttpRequest.prototype.send = originalXhrSend;
    document.getElementById(STATUS_ID)?.remove();
    if (window[STATE_KEY]?.cleanup === stop) delete window[STATE_KEY];
  }

  function stop() {
    settled = true;
    cleanup();
  }

  function finish(payload, status, observedEndpoint, captureSource) {
    if (settled) return;
    settled = true;
    cleanup();
    const summary = buildSummary(payload, status, observedEndpoint, captureSource);
    console.info("[codex-usage-monitor subscription summary]", summary);
    showDialog("ChatGPT 订阅信息 JSON", summary);
  }

  async function captureFetchResponse(response) {
    if (settled || !isTargetRequest(response.url)) return;
    try {
      const text = await response.clone().text();
      const payload = text ? JSON.parse(text) : null;
      if (response.ok && payload) {
        if (isAnonymousGuestFallback(payload)) {
          showCaptureStatus("捕获到访客兜底响应，已忽略。请关闭并重新打开 ChatGPT 的订阅设置，让网页发送带账户上下文的请求。");
          return;
        }
        finish(payload, response.status, response.url, "page_fetch");
      } else {
        showCaptureStatus(`捕获到请求，但返回 HTTP ${response.status}。请重新打开订阅设置再试一次。`);
      }
    } catch (error) {
      console.warn("[codex-usage-monitor] Failed to inspect subscription response", error);
    }
  }

  async function wrappedFetch(...args) {
    const response = await Reflect.apply(originalFetch, this, args);
    if (isTargetRequest(args[0])) void captureFetchResponse(response);
    return response;
  }

  function wrappedXhrOpen(method, url, ...rest) {
    if (isTargetRequest(url)) xhrUrls.set(this, new URL(String(url), location.href).toString());
    return Reflect.apply(originalXhrOpen, this, [method, url, ...rest]);
  }

  function wrappedXhrSend(...args) {
    const observedEndpoint = xhrUrls.get(this);
    if (observedEndpoint) {
      this.addEventListener("load", () => {
        if (settled) return;
        try {
          const payload = this.responseType === "json"
            ? this.response
            : JSON.parse(this.responseText || "null");
          if (this.status >= 200 && this.status < 300 && payload) {
            if (isAnonymousGuestFallback(payload)) {
              showCaptureStatus("捕获到访客兜底响应，已忽略。请关闭并重新打开 ChatGPT 的订阅设置。");
              return;
            }
            finish(payload, this.status, observedEndpoint, "page_xhr");
          }
        } catch (error) {
          console.warn("[codex-usage-monitor] Failed to inspect subscription XHR response", error);
        }
      }, { once: true });
    }
    return Reflect.apply(originalXhrSend, this, args);
  }

  async function authenticatedSubscriptionRequest() {
    let accessToken = null;
    try {
      const sessionResponse = await originalFetch("/api/auth/session", {
        method: "GET",
        credentials: "include",
        cache: "no-store",
        headers: { Accept: "application/json" }
      });
      if (sessionResponse.ok) {
        const session = await sessionResponse.json();
        const candidate = session?.accessToken
          ?? session?.access_token
          ?? session?.user?.accessToken
          ?? null;
        if (typeof candidate === "string" && candidate.length > 20) {
          accessToken = candidate;
        }
      }
    } catch (error) {
      console.info("[codex-usage-monitor] Session token endpoint unavailable", error);
    }

    const headers = {
      Accept: "application/json",
      "X-OpenAI-Target-Path": endpointPath,
      "X-OpenAI-Target-Route": "/backend-api/accounts/check/{version}"
    };
    if (accessToken) headers.Authorization = `Bearer ${accessToken}`;

    try {
      const response = await originalFetch(endpoint, {
        method: "GET",
        credentials: "include",
        cache: "no-store",
        headers
      });
      return {
        response,
        captureSource: accessToken ? "authenticated_direct_fetch" : "cookie_direct_fetch"
      };
    } finally {
      accessToken = null;
    }
  }

  window.fetch = wrappedFetch;
  XMLHttpRequest.prototype.open = wrappedXhrOpen;
  XMLHttpRequest.prototype.send = wrappedXhrSend;
  window[STATE_KEY] = { cleanup: stop };

  showCaptureStatus("正在读取当前网页会话，并重新请求订阅接口。若未成功，脚本会继续监听网页请求。");

  try {
    const { response, captureSource } = await authenticatedSubscriptionRequest();
    const text = await response.text();
    const payload = text ? JSON.parse(text) : null;
    if (response.ok && payload) {
      if (isAnonymousGuestFallback(payload)) {
        showCaptureStatus("认证重发仍只返回访客身份，监听已继续运行。可在网页中触发任意账户请求后再试。");
      } else {
        finish(payload, response.status, response.url || endpoint, captureSource);
      }
    } else if (!settled) {
      showCaptureStatus(`直接读取返回 HTTP ${response.status}。监听已继续运行，请关闭并重新打开 ChatGPT 的订阅设置。`);
    }
  } catch (error) {
    if (!settled) {
      console.info("[codex-usage-monitor] Direct subscription request unavailable; waiting for the page request", error);
      showCaptureStatus("直接读取未成功。监听已继续运行，请关闭并重新打开 ChatGPT 的订阅设置。");
    }
  }
})();
