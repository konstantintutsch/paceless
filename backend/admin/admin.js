// Admin dashboard: signs in at /admin/login, manages the users with the endpoints under
// /admin/users and the feedback with the ones under /admin/feedback. The tokens stay in the session storage
// of the tab, so closing it signs out.

"use strict";

const $ = (id) => document.getElementById(id);

const TOKENS_KEY = "paceless-admin-tokens";
const ACTIVE_DAYS = 7;

let tokens = load();
let users = [];
let feedback = [];
let me = null;
// One refresh at a time, the server replaces the refresh token on every refresh
let refreshing = null;

function load() {
  try {
    return JSON.parse(sessionStorage.getItem(TOKENS_KEY));
  } catch {
    return null;
  }
}

function store(value) {
  tokens = value;
  try {
    if (value) {
      sessionStorage.setItem(TOKENS_KEY, JSON.stringify(value));
    } else {
      sessionStorage.removeItem(TOKENS_KEY);
    }
  } catch {
    // Without storage, the session lasts until the page is reloaded
  }
}

class SignedOut extends Error {}

async function request(method, path, body) {
  const headers = {};
  if (body !== undefined) {
    headers["Content-Type"] = "application/json";
  }
  if (tokens) {
    headers.Authorization = `Bearer ${tokens.access_token}`;
  }

  return fetch(path, {
    method,
    headers,
    body: body === undefined ? undefined : JSON.stringify(body),
  });
}

async function refresh() {
  refreshing ??= (async () => {
    const response = await request("POST", "/auth/refresh", { refresh_token: tokens.refresh_token });
    store(response.ok ? await response.json() : null);
    return response.ok;
  })().finally(() => {
    refreshing = null;
  });

  return refreshing;
}

// Calls an endpoint as the signed-in admin, refreshing the access token once it expired
async function api(method, path, body) {
  if (!tokens) {
    throw new SignedOut();
  }

  const used = tokens.access_token;
  let response = await request(method, path, body);
  if (response.status === 401 && tokens) {
    // Another request may have refreshed the tokens in the meantime
    if (tokens.access_token !== used || (await refresh())) {
      response = await request(method, path, body);
    }
  }
  if (response.status === 401 || response.status === 403) {
    store(null);
    throw new SignedOut(response.status === 403 ? "This account is no longer an admin." : "");
  }

  return response;
}

// Views

function show(view) {
  for (const id of ["loading", "login", "dashboard"]) {
    $(id).hidden = id !== view;
  }
}

function showLogin(message = "") {
  $("login-form").reset();
  $("login-code-field").hidden = true;
  setLoginMessage(message);
  show("login");
  $("login-email").focus();
}

function setLoginMessage(text, info = false) {
  $("login-message").textContent = text;
  $("login-message").classList.toggle("info", info);
}

let toastTimer;
function toast(text) {
  const element = $("toast");
  element.textContent = text;
  element.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    element.hidden = true;
  }, 3000);
}

function confirmAction({ title, text, action, danger }) {
  const dialog = $("confirm");
  $("confirm-title").textContent = title;
  $("confirm-text").textContent = text;
  $("confirm-button").textContent = action;
  $("confirm-button").classList.toggle("danger", Boolean(danger));
  dialog.returnValue = "";
  dialog.showModal();

  return new Promise((resolve) => {
    dialog.addEventListener("close", () => resolve(dialog.returnValue === "confirm"), { once: true });
  });
}

// Pages of the dashboard, chosen by the hash of the URL

const PAGES = ["users", "feedback"];

function showPage() {
  const page = PAGES.includes(location.hash.slice(1)) ? location.hash.slice(1) : PAGES[0];
  for (const id of PAGES) {
    $(`page-${id}`).hidden = id !== page;
  }
  for (const link of document.querySelectorAll(".tabs a")) {
    if (link.dataset.page === page) {
      link.setAttribute("aria-current", "page");
    } else {
      link.removeAttribute("aria-current");
    }
  }
}

window.addEventListener("hashchange", showPage);

// Signing in

$("login-form").addEventListener("submit", async (event) => {
  event.preventDefault();

  const email = $("login-email").value;
  const password = $("login-password").value;
  const code = $("login-code").value.trim();
  if (!email || !password) {
    setLoginMessage("Enter your email address and password.");
    return;
  }

  $("login-submit").disabled = true;
  try {
    const response = await request("POST", "/admin/login", {
      email,
      password,
      code: code === "" ? null : code,
    });

    switch (response.status) {
      case 200:
        store(await response.json());
        await openDashboard();
        break;
      case 400:
        setLoginMessage("Enter a valid email address.");
        break;
      case 401:
        setLoginMessage($("login-code-field").hidden ? "Wrong email address or password." : "Wrong code.");
        break;
      case 403:
        setLoginMessage("This account is no admin.");
        break;
      case 428:
        $("login-code-field").hidden = false;
        setLoginMessage("Enter the code of your authenticator app.", true);
        $("login-code").focus();
        break;
      case 429:
        setLoginMessage("Too many attempts. Try again in a minute.");
        break;
      default:
        setLoginMessage("The server could not sign you in. Try again later.");
    }
  } catch {
    setLoginMessage("The server cannot be reached.");
  } finally {
    $("login-submit").disabled = false;
  }
});

$("sign-out").addEventListener("click", async () => {
  try {
    await api("POST", "/auth/logout");
  } catch {
    // Signed out locally either way
  }
  store(null);
  showLogin();
});

// Dashboard

async function openDashboard() {
  try {
    const [meResponse] = await Promise.all([api("GET", "/users/me"), loadUsers(), loadFeedback()]);
    me = meResponse.ok ? await meResponse.json() : null;
    $("me").textContent = me ? me.email : "";
    // The rows mark the own account, which is only known now
    render();
    showPage();
    show("dashboard");
  } catch (error) {
    handle(error);
  }
}

async function loadUsers() {
  const response = await api("GET", "/admin/users");
  if (!response.ok) {
    throw new Error("The users could not be loaded.");
  }
  users = await response.json();
  render();
}

async function loadFeedback() {
  const response = await api("GET", "/admin/feedback");
  if (!response.ok) {
    throw new Error("The feedback could not be loaded.");
  }
  feedback = await response.json();
  renderFeedback();
}

function handle(error) {
  if (error instanceof SignedOut) {
    showLogin(error.message);
  } else if (error instanceof TypeError) {
    toast("The server cannot be reached.");
  } else {
    toast(error.message || "Something went wrong.");
  }
}

const dateFormat = new Intl.DateTimeFormat(undefined, { day: "numeric", month: "short", year: "numeric" });
const relativeFormat = new Intl.RelativeTimeFormat(undefined, { numeric: "auto" });

function relative(date) {
  const seconds = (date - Date.now()) / 1000;
  const units = [
    ["year", 365 * 24 * 3600],
    ["month", 30 * 24 * 3600],
    ["day", 24 * 3600],
    ["hour", 3600],
    ["minute", 60],
  ];
  for (const [unit, length] of units) {
    if (Math.abs(seconds) >= length) {
      return relativeFormat.format(Math.round(seconds / length), unit);
    }
  }
  return "just now";
}

// `dataset` and `attributes` are set one by one, assigning them would replace read-only properties
function element(tag, { dataset = {}, attributes = {}, ...properties } = {}, children = []) {
  const node = document.createElement(tag);
  Object.assign(node, properties);
  Object.assign(node.dataset, dataset);
  for (const [key, value] of Object.entries(attributes)) {
    node.setAttribute(key, value);
  }
  node.append(...children);
  return node;
}

function render() {
  const activeSince = Date.now() - ACTIVE_DAYS * 24 * 3600 * 1000;
  $("stat-users").textContent = users.length;
  $("stat-active").textContent = users.filter(
    (user) => user.last_used_at && new Date(user.last_used_at) >= activeSince,
  ).length;
  $("stat-totp").textContent = users.filter((user) => user.totp_enabled).length;
  $("stat-admins").textContent = users.filter((user) => user.admin).length;

  const query = $("search").value.trim().toLowerCase();
  const shown = users.filter((user) => user.email.includes(query));

  $("users").replaceChildren(...shown.map(row));
  $("empty").hidden = shown.length > 0;
  $("empty").textContent = users.length === 0 ? "No users yet." : "No user matches the search.";
}

function renderFeedback() {
  const fresh = feedback.filter((item) => !item.done_at);
  // Done feedback shows the one marked last first
  const done = feedback
    .filter((item) => item.done_at)
    .sort((a, b) => new Date(b.done_at) - new Date(a.done_at));

  $("feedback-new").replaceChildren(...fresh.map(feedbackCard));
  $("feedback-new-empty").hidden = fresh.length > 0;
  $("feedback-done").replaceChildren(...done.map(feedbackCard));
  $("feedback-done-empty").hidden = done.length > 0;

  $("feedback-count").textContent = fresh.length;
  $("feedback-count").hidden = fresh.length === 0;
}

function feedbackCard(item) {
  const created = new Date(item.created_at);
  const meta = [
    element("span", { className: "feedback-email", textContent: item.email }),
    // Signed out, the sender entered the email address
    element("span", { textContent: item.account ? "Account" : "No account" }),
    element("span", { title: created.toLocaleString(), textContent: relative(created) }),
  ];
  if (item.done_at) {
    const done = new Date(item.done_at);
    meta.push(element("span", { title: done.toLocaleString(), textContent: `Done ${relative(done)}` }));
  }

  const button = element("button", {
    type: "button",
    className: "button",
    textContent: item.done_at ? "Mark as new" : "Mark as done",
  });
  button.addEventListener("click", () => setFeedbackDone(item, !item.done_at, button));

  return element("article", { className: "card feedback-item" }, [
    element("div", { className: "feedback-head" }, [element("h3", { textContent: item.title }), button]),
    element("p", { className: "feedback-meta muted" }, meta),
    element("p", { className: "feedback-body", textContent: item.body }),
  ]);
}

async function setFeedbackDone(item, done, button) {
  button.disabled = true;
  try {
    const response = await api("PUT", `/admin/feedback/${item.id}/done`, { done });
    if (response.status === 404) {
      toast("This feedback no longer exists.");
    } else if (!response.ok) {
      toast("Something went wrong.");
    } else {
      toast(done ? "Marked as done." : "Marked as new.");
    }
    await loadFeedback();
  } catch (error) {
    handle(error);
  } finally {
    button.disabled = false;
  }
}

function row(user) {
  const self = me && user.email === me.email;
  const badges = [];
  if (self) {
    badges.push(element("span", { className: "badge", textContent: "You" }));
  }
  if (user.admin) {
    badges.push(element("span", { className: "badge strong", textContent: "Admin" }));
  }
  if (user.totp_enabled) {
    badges.push(element("span", { className: "badge", textContent: "2FA" }));
  }

  const created = new Date(user.created_at);
  const lastUsed = user.last_used_at ? new Date(user.last_used_at) : null;

  return element("tr", {}, [
    element("td", { className: "email-cell" }, [
      element("div", { className: "email" }, [element("span", { textContent: user.email }), ...badges]),
    ]),
    element("td", { className: "date", title: created.toLocaleString(), dataset: { label: "Created" } }, [
      dateFormat.format(created),
    ]),
    element("td", { className: "number", dataset: { label: "Devices" } }, [String(user.sessions)]),
    element(
      "td",
      { className: "date", title: lastUsed ? lastUsed.toLocaleString() : "", dataset: { label: "Last active" } },
      [lastUsed ? relative(lastUsed) : "Never"],
    ),
    element("td", { className: "actions" }, [menu(user, self)]),
  ]);
}

function menu(user, self) {
  const item = (text, onClick, danger = false) => {
    const button = element("button", { type: "button", textContent: text, className: danger ? "danger" : "" });
    button.addEventListener("click", () => {
      details.open = false;
      onClick();
    });
    return button;
  };

  const items = [];
  if (!self) {
    items.push(
      item(user.admin ? "Remove admin role" : "Make admin", () => setAdmin(user, !user.admin)),
    );
  }
  items.push(item(self ? "Sign out other devices" : "Sign out all devices", () => signOut(user, self)));
  if (user.totp_enabled) {
    items.push(item("Disable two-factor authentication", () => disableTotp(user)));
  }
  if (!self) {
    items.push(element("hr"), item("Delete account", () => deleteUser(user), true));
  }

  const details = element("details", { className: "menu" }, [
    element("summary", {
      title: "Actions",
      textContent: "⋯",
      attributes: { "aria-label": `Actions for ${user.email}` },
    }),
    element("div", { className: "menu-items" }, items),
  ]);
  details.addEventListener("toggle", () => {
    if (details.open) {
      for (const other of document.querySelectorAll("details.menu[open]")) {
        if (other !== details) {
          other.open = false;
        }
      }
    }
  });
  return details;
}

// Closes an open menu on a click elsewhere or Escape
document.addEventListener("click", (event) => {
  for (const open of document.querySelectorAll("details.menu[open]")) {
    if (!open.contains(event.target)) {
      open.open = false;
    }
  }
});
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") {
    for (const open of document.querySelectorAll("details.menu[open]")) {
      open.open = false;
      open.querySelector("summary").focus();
    }
  }
});

$("search").addEventListener("input", render);

// Runs an action on a user, then shows the users as they are now
async function act(method, path, body, done) {
  try {
    const response = await api(method, path, body);
    if (response.status === 404) {
      toast("This user no longer exists.");
    } else if (response.status === 409) {
      toast("You cannot do this to your own account.");
    } else if (!response.ok) {
      toast("Something went wrong.");
    } else {
      toast(done);
    }
    await loadUsers();
  } catch (error) {
    handle(error);
  }
}

async function setAdmin(user, admin) {
  const confirmed = await confirmAction(
    admin
      ? {
          title: "Make admin?",
          text: `${user.email} will be able to manage all users here, including you.`,
          action: "Make admin",
        }
      : {
          title: "Remove admin role?",
          text: `${user.email} will no longer be able to open the admin dashboard.`,
          action: "Remove",
        },
  );
  if (confirmed) {
    await act("PUT", `/admin/users/${user.id}/admin`, { admin }, admin ? "Admin role granted." : "Admin role removed.");
  }
}

async function signOut(user, self) {
  const confirmed = await confirmAction({
    title: self ? "Sign out other devices?" : "Sign out all devices?",
    text: self
      ? "All your devices but this browser will need to sign in again."
      : `All devices of ${user.email} will need to sign in again. Their data stays.`,
    action: "Sign out",
  });
  if (confirmed) {
    await act("DELETE", `/admin/users/${user.id}/sessions`, undefined, "Devices signed out.");
  }
}

async function disableTotp(user) {
  const confirmed = await confirmAction({
    title: "Disable two-factor authentication?",
    text: `${user.email} will sign in with the password only, e.g. after losing the authenticator app.`,
    action: "Disable",
    danger: true,
  });
  if (confirmed) {
    await act("DELETE", `/admin/users/${user.id}/totp`, undefined, "Two-factor authentication disabled.");
  }
}

async function deleteUser(user) {
  const confirmed = await confirmAction({
    title: "Delete account?",
    text: `The account of ${user.email} and all its synced data will be deleted. This cannot be undone.`,
    action: "Delete",
    danger: true,
  });
  if (confirmed) {
    await act("DELETE", `/admin/users/${user.id}`, undefined, "Account deleted.");
  }
}

// Start

if (tokens) {
  openDashboard();
} else {
  showLogin();
}
