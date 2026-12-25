<script lang="ts">
  import { plainError } from '$lib/errors';
  import { onMount } from 'svelte';
  import { commands, type McpView } from '$lib/bindings';
  import Toggle from './Toggle.svelte';

  let view = $state<McpView | null>(null);
  let error = $state('');
  let copied = $state('');

  async function load() {
    try {
      const r = await commands.mcpStatus();
      if (r.status === 'ok') view = r.data;
    } catch {
      // Running outside the desktop app: nothing to show.
    }
  }
  async function toggle(on: boolean) {
    error = '';
    const r = await commands.setMcpEnabled(on);
    if (r.status === 'error') error = plainError(r.error).text;
    else view = r.data;
  }
  async function reset() {
    error = '';
    const r = await commands.resetMcpToken();
    if (r.status === 'error') error = plainError(r.error).text;
    else view = r.data;
  }
  async function copy(text: string, what: string) {
    // eslint-disable-next-line no-undef
    await navigator.clipboard.writeText(text);
    copied = what;
  }

  onMount(load);
</script>

{#if view}
  <section>
    <h2>Use CeeVee from Claude and ChatGPT</h2>
    <p>
      Let Claude, ChatGPT or another AI app that supports MCP read your jobs, applications, companies and
      profile. It can ask for a status change, but nothing changes until you approve it in CeeVee.
      The connection stays on this computer and needs the secret below.
    </p>
    <div class="line">
      <Toggle checked={view.enabled} label="Let Claude, ChatGPT and other AI apps on this computer use CeeVee" onchange={toggle} />
      <span>Let Claude, ChatGPT and other AI apps on this computer use CeeVee</span>
    </div>
    {#if error}<p role="alert">{error}</p>{/if}
    {#if view.running}
      <p>Address: <code>{view.url}</code></p>
      <p>To add CeeVee to Claude Code, run this in a terminal:</p>
      <pre>{view.claude_code_command}</pre>
      {#if view.claude_desktop_config}
        <p>For Claude Desktop, add this to its config file (Settings, Developer, Edit Config), then restart it:</p>
        <pre>{view.claude_desktop_config}</pre>
        <div class="row">
          <button class="ghost" onclick={() => copy(view!.claude_desktop_config, 'Claude Desktop settings')}>Copy Claude Desktop settings</button>
        </div>
      {/if}
      <div class="row">
        <button class="ghost" onclick={() => copy(view!.claude_code_command, 'command')}>Copy command</button>
        <button class="ghost" onclick={() => copy(view!.token, 'secret')}>Copy secret</button>
        <button class="ghost" onclick={reset}>Make a new secret</button>
      </div>
      <h3>ChatGPT</h3>
      <p>
        ChatGPT on the web only connects to public https addresses, so it cannot reach CeeVee on this
        computer. ChatGPT's desktop app can add a local MCP server in its settings (MCP servers, Add
        server, Streamable HTTP): use the address above and send the header
        <code>Authorization: Bearer</code> followed by your secret. OpenAI says that setting belongs to
        its Codex tool, and does not say whether ordinary ChatGPT chats use it, so we have not
        confirmed it works there.
      </p>
      {#if copied}<p>Copied the {copied}.</p>{/if}
      <p>Making a new secret disconnects every AI app until you set it up again.</p>
    {/if}
  </section>
{/if}

<style>
  .line { display: flex; align-items: center; gap: 8px; margin: 8px 0; }
  .row { display: flex; gap: 8px; flex-wrap: wrap; }
  pre { white-space: pre-wrap; word-break: break-all; border: 0; box-shadow: var(--sheen), var(--elev-1); background: var(--surface); padding: 8px 12px; }
</style>
