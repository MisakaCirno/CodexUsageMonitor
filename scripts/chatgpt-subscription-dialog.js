(async () => {
  const DIALOG_ID = "codex-usage-subscription-dialog";
  const endpointPath = "/backend-api/accounts/check/v4-2023-04-27";
  const timezoneOffsetMin = new Date().getTimezoneOffset();
  const endpoint = `${endpointPath}?timezone_offset_min=${encodeURIComponent(timezoneOffsetMin)}`;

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
      structure: account.structure ?? null,
      plan_type: account.plan_type ?? null,
      workspace_type: account.workspace_type ?? null,
      has_previously_paid_subscription: account.has_previously_paid_subscription ?? null,
      entitlement: summarizeEntitlement(node?.entitlement),
      last_active_subscription: {
        purchase_origin_platform: lastActive.purchase_origin_platform ?? null,
        will_renew: lastActive.will_renew ?? null,
        cancellation_outcome: lastActive.cancellation_outcome ?? null
      },
      can_access_with_session: node?.can_access_with_session ?? null
    };
  }

  function buildSummary(payload, response) {
    const accounts = payload?.accounts && typeof payload.accounts === "object" ? payload.accounts : {};
    const accountEntries = Object.entries(accounts);
    const defaultKey = payload?.account_ordering?.[0] ?? accountEntries[0]?.[0] ?? "default";
    const defaultNode = accounts[defaultKey] ?? payload?.default ?? null;

    return {
      checked_at: dateInfo(new Date().toISOString()),
      endpoint,
      http_status: response.status,
      timezone_offset_min: timezoneOffsetMin,
      account_count: accountEntries.length,
      account_ordering_masked: Array.isArray(payload?.account_ordering)
        ? payload.account_ordering.map(maskId)
        : [],
      default_account: summarizeAccountNode(defaultNode, defaultKey),
      accounts: accountEntries.map(([key, node]) => summarizeAccountNode(node, key)),
      raw_top_level_keys: payload && typeof payload === "object" ? Object.keys(payload) : []
    };
  }

  function showDialog(title, data) {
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
    note.textContent = "已脱敏：不会显示完整 account/user/subscription id，也不会读取或打印 token/cookie。";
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

  try {
    if (!/(^|\.)chatgpt\.com$/i.test(location.hostname)) {
      showDialog("订阅接口检查失败", {
        error: "请先打开 https://chatgpt.com/ 页面，再在该页面的 DevTools Console 中执行这段脚本。",
        current_origin: location.origin
      });
      return;
    }

    showDialog("正在读取订阅接口...", { endpoint, status: "loading" });

    const response = await fetch(endpoint, {
      method: "GET",
      credentials: "include",
      cache: "no-store",
      headers: {
        Accept: "application/json"
      }
    });

    if (response.status === 401) {
      showDialog("订阅接口检查失败", {
        endpoint,
        http_status: 401,
        error: "401 Unauthorized：通常表示当前浏览器没有有效 ChatGPT 登录态，或该接口需要额外认证上下文。"
      });
      return;
    }

    const text = await response.text();
    let payload = null;
    try {
      payload = text ? JSON.parse(text) : null;
    } catch (error) {
      showDialog("订阅接口返回非 JSON", {
        endpoint,
        http_status: response.status,
        parse_error: error instanceof Error ? error.message : String(error),
        response_preview: text.slice(0, 1000)
      });
      return;
    }

    if (!response.ok) {
      showDialog("订阅接口检查失败", {
        endpoint,
        http_status: response.status,
        payload
      });
      return;
    }

    const summary = buildSummary(payload, response);
    console.info("[codex-usage-monitor subscription summary]", summary);
    showDialog("ChatGPT 订阅信息 JSON", summary);
  } catch (error) {
    showDialog("订阅接口检查失败", {
      endpoint,
      error: error instanceof Error ? error.message : String(error)
    });
  }
})();
