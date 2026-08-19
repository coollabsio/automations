import { createFileRoute } from '@tanstack/react-router';
import { LegalPage } from '@/components/legal-page';

export const Route = createFileRoute('/terms')({ component: Terms });

function Terms() {
  return (
    <LegalPage
      title="Terms of Service"
      summary="These terms govern your use of Coolbot, Modmail, the Coolbot website, documentation, and private dashboard."
      relatedHref="/privacy"
      relatedLabel="Read the Privacy Policy"
    >
      <section>
        <h2>1. About Coolbot</h2>
        <p>
          Coolbot is operated by coolLabs Solutions Kft. (“coolLabs”, “we”, “us”, or “our”) for the official coolLabs Discord community. It supports community verification, onboarding, self roles, product support workflows, moderation, member safety, Modmail, and internal operations.
        </p>
        <p>
          These terms apply to community members who interact with Coolbot or Modmail and to authorized team members who use the private dashboard. By using these services, you agree to these terms and the <a href="https://discord.com/terms" target="_blank" rel="noreferrer">Discord Terms of Service</a>.
        </p>
      </section>

      <section>
        <h2>2. Eligibility and accounts</h2>
        <p>
          You must be allowed to use Discord under Discord's terms and the laws that apply to you. You are responsible for your Discord account and for activity performed through it.
        </p>
        <p>
          Dashboard access is restricted to individually approved coolLabs team accounts. Access is personal, may not be shared, and may be revoked at any time. Attempting to bypass the dashboard allowlist, session controls, or other access restrictions is prohibited.
        </p>
      </section>

      <section>
        <h2>3. Community rules and acceptable use</h2>
        <p>When using Coolbot, Modmail, or the coolLabs Discord community, you must not:</p>
        <ul>
          <li>Violate Discord's terms, community guidelines, or the rules published in the coolLabs server.</li>
          <li>Use the services for unlawful, abusive, threatening, deceptive, or harassing activity.</li>
          <li>Submit spam, malicious files, malware, credentials that do not belong to you, or content that infringes another person's rights.</li>
          <li>Probe, disrupt, overload, reverse engineer, or bypass the services or their security controls.</li>
          <li>Misuse support, paging, Modmail, private-detail requests, or moderation features.</li>
          <li>Impersonate coolLabs staff, moderators, contributors, or another community member.</li>
        </ul>
        <p>
          Product support belongs in the configured support forums. Modmail is for contacting the moderation team and must not be used as a replacement for product support or bug reporting.
        </p>
      </section>

      <section>
        <h2>4. Automated actions</h2>
        <p>
          Coolbot performs configured automated actions, including verification, role changes, post tagging and closure, message responses, sensitive-information warnings, moderation rules, and honeypot enforcement. The honeypot may remove a member and ask Discord to delete their recent server messages.
        </p>
        <p>
          Automation can be affected by message context, Discord permissions, configuration, and service availability. Moderators may review or correct an action where the available tools allow it. Access to the server or a particular channel is not guaranteed.
        </p>
      </section>

      <section>
        <h2>5. Content you submit</h2>
        <p>
          You retain any rights you have in messages, files, and other content you submit. You give coolLabs permission to process, copy, forward, display, and retain that content only as needed to operate support, moderation, Modmail, safety, and related community workflows.
        </p>
        <p>
          Do not post secrets, private keys, access tokens, passwords, or unnecessary personal information. The sensitive-information scanner is a safety aid and cannot detect every sensitive value. You remain responsible for revoking exposed credentials and removing information from systems where it was shared.
        </p>
      </section>

      <section>
        <h2>6. Third-party services</h2>
        <p>
          Coolbot depends on services including Discord, GitHub, Cloudflare, hosting infrastructure, product documentation providers, and ntfy. Your use of those services is also governed by their own terms and policies. We do not control third-party availability or changes to their APIs.
        </p>
      </section>

      <section>
        <h2>7. Availability and changes</h2>
        <p>
          Coolbot is provided for the coolLabs community on an “as is” and “as available” basis. We may change, suspend, or discontinue any feature; update server configuration; restrict an account; or remove stored operational data when reasonably necessary.
        </p>
        <p>
          We do not promise uninterrupted operation, complete detection, error-free automation, or permanent preservation of messages, tickets, logs, metrics, or dashboard history.
        </p>
      </section>

      <section>
        <h2>8. Disclaimer and limitation of liability</h2>
        <p>
          To the extent permitted by law, coolLabs disclaims implied warranties and is not liable for indirect, incidental, special, consequential, or punitive damages, loss of data, loss of access, or losses caused by Discord or another third-party service.
        </p>
        <p>
          Nothing in these terms excludes liability that cannot legally be excluded or limits mandatory rights you may have under applicable consumer law.
        </p>
      </section>

      <section>
        <h2>9. Suspension and termination</h2>
        <p>
          We may restrict or terminate access to Coolbot features, the dashboard, or the coolLabs Discord community when an account violates these terms, server rules, applicable law, or creates a security or operational risk. You may stop using the services or leave the Discord server at any time.
        </p>
      </section>

      <section>
        <h2>10. Governing law</h2>
        <p>
          These terms are governed by the laws of Hungary, without regard to conflict-of-law rules. Mandatory protections and courts available to consumers under applicable law remain unaffected.
        </p>
      </section>

      <section>
        <h2>11. Changes to these terms</h2>
        <p>
          We may update these terms when Coolbot, our operating practices, or legal requirements change. The effective date at the top identifies the current version. Continued use after an update means you accept the revised terms.
        </p>
      </section>

      <section>
        <h2>12. Contact</h2>
        <p>
          For questions about these terms, use the contact options listed in the <a href="https://coolify.io/docs/contact" target="_blank" rel="noreferrer">coolLabs contact documentation</a>. Community moderation matters should be sent through Modmail in Discord.
        </p>
      </section>
    </LegalPage>
  );
}
