document
  .querySelector("#print")
  ?.addEventListener("click", () => window.print());
document.querySelector("#download")?.addEventListener("click", () => {
  const file = new Blob([document.querySelector("#codes").textContent], {
    type: "text/plain",
  });
  const link = document.createElement("a");
  link.href = URL.createObjectURL(file);
  link.download = "suitemod-recovery-codes.txt";
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 5000);
});

const login = document.querySelector("#passkey");
const adding = location.pathname === "/administration/register";
const form = document.querySelector("form");
const feedback = document.querySelector("#feedback");
async function submit(path, payload) {
  const response = await fetch("/administration/" + path, {
    method: "POST",
    redirect: "error",
    headers: {
      "X-CSRF-TOKEN": form.elements._token.value,
      Accept: "application/json",
      "Content-Type": "application/json",
    },
    body: JSON.stringify(payload),
  });
  if (!response.ok) throw new Error();
  return response;
}
async function usePasskey(event) {
  event.preventDefault();
  if (!adding && !form.elements.email.reportValidity()) return;
  const button = login ?? form.querySelector("button");
  button.disabled = true;
  feedback.textContent = "";
  try {
    const payload = adding
      ? Object.fromEntries(new FormData(form))
      : { email: form.elements.email.value };
    const challenge = await submit(adding ? "register" : "passkey", payload);
    if (adding) form.reset();
    const { publicKey } = await challenge.json();
    const credential = adding
      ? await navigator.credentials.create({
          publicKey:
            PublicKeyCredential.parseCreationOptionsFromJSON(publicKey),
        })
      : await navigator.credentials.get({
          publicKey: PublicKeyCredential.parseRequestOptionsFromJSON(publicKey),
        });
    await submit(adding ? "register/save" : "passkey/login", {
      credential: credential.toJSON(),
    });
    location.assign(
      adding ? "/administration/security" : "/administration/home",
    );
  } catch {
    feedback.textContent = adding
      ? "Couldn’t add this passkey. Check your password and use a new authenticator code."
      : "Couldn’t use a passkey. Check your email address, try again or sign in with a password.";
  } finally {
    button.disabled = false;
  }
}
if (
  window.PublicKeyCredential?.parseCreationOptionsFromJSON &&
  window.PublicKeyCredential?.parseRequestOptionsFromJSON &&
  PublicKeyCredential.prototype.toJSON
) {
  if (login) {
    login.hidden = false;
    login.addEventListener("click", usePasskey);
  }
  if (adding) form.addEventListener("submit", usePasskey);
} else if (adding) {
  form.querySelector("button").disabled = true;
  feedback.textContent =
    "Use a browser that supports passkeys to add a device.";
}
