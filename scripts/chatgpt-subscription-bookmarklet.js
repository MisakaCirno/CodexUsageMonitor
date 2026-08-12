(async () => {
  if (!/(^|\.)chatgpt\.com$/i.test(location.hostname)) {
    alert("请先打开 https://chatgpt.com/，再点击 Codex 订阅采集书签。");
    return;
  }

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

  function summarizeAccount(node, key) {
    const account = node?.account ?? {};
    const lastActive = node?.last_active_subscription ?? {};
    return {
      account_key_masked: maskId(key),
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

  let accessToken = null;
  try {
    const sessionResponse = await fetch("/api/auth/session", {
      credentials: "include",
      cache: "no-store",
      headers: { Accept: "application/json" }
    });
    if (!sessionResponse.ok) throw new Error(`登录会话读取失败：HTTP ${sessionResponse.status}`);
    const session = await sessionResponse.json();
    const candidate = session?.accessToken
      ?? session?.access_token
      ?? session?.user?.accessToken
      ?? null;
    if (typeof candidate !== "string" || candidate.length <= 20) {
      throw new Error("当前网页没有返回可用的登录会话，请确认已登录 ChatGPT。");
    }
    accessToken = candidate;

    const response = await fetch(endpoint, {
      credentials: "include",
      cache: "no-store",
      headers: {
        Accept: "application/json",
        Authorization: `Bearer ${accessToken}`,
        "X-OpenAI-Target-Path": endpointPath,
        "X-OpenAI-Target-Route": "/backend-api/accounts/check/{version}"
      }
    });
    if (!response.ok) throw new Error(`订阅接口请求失败：HTTP ${response.status}`);
    const payload = await response.json();
    const accountMap = payload?.accounts && !Array.isArray(payload.accounts) && typeof payload.accounts === "object"
      ? payload.accounts
      : {};
    const entries = Object.entries(accountMap);
    const defaultKey = payload?.account_ordering?.[0] ?? entries[0]?.[0] ?? "default";
    const defaultNode = accountMap[defaultKey] ?? payload?.default ?? payload?.default_account ?? null;
    const candidates = entries.length
      ? entries
      : Array.isArray(payload?.accounts)
        ? payload.accounts.map((node, index) => [String(index), node])
        : defaultNode
          ? [[defaultKey, defaultNode]]
          : [];
    const seen = new Set();
    const accounts = [];
    for (const [key, node] of candidates) {
      const identity = node?.account?.account_id
        ?? node?.account_id
        ?? node?.entitlement?.subscription_id
        ?? key;
      if (seen.has(identity)) continue;
      seen.add(identity);
      accounts.push(summarizeAccount(node, key));
    }

    const summary = {
      checked_at: dateInfo(new Date().toISOString()),
      endpoint: response.url || endpoint,
      http_status: response.status,
      capture_source: "bookmarklet_authenticated_fetch",
      timezone_offset_min: timezoneOffsetMin,
      account_count: accounts.length,
      account_ordering_masked: Array.isArray(payload?.account_ordering)
        ? payload.account_ordering.map(maskId)
        : [],
      default_account: defaultNode ? summarizeAccount(defaultNode, defaultKey) : accounts[0] ?? null,
      accounts,
      raw_top_level_keys: payload && typeof payload === "object" ? Object.keys(payload) : []
    };
    const output = JSON.stringify(summary, null, 2);
    let copied = false;
    try {
      await navigator.clipboard.writeText(output);
      copied = true;
    } catch {
      const textarea = document.createElement("textarea");
      textarea.value = output;
      textarea.style.cssText = "position:fixed;left:-9999px;top:0";
      document.body.append(textarea);
      textarea.select();
      copied = document.execCommand("copy");
      textarea.remove();
    }

    if (copied) {
      alert("订阅信息已脱敏并复制到剪贴板，请返回 Codex Usage Monitor 粘贴导入。");
    } else {
      prompt("自动复制失败，请复制下面的订阅信息：", output);
    }
  } catch (error) {
    alert(`订阅信息采集失败：${error instanceof Error ? error.message : String(error)}`);
  } finally {
    accessToken = null;
  }
})();
