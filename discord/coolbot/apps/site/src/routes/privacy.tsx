import { createFileRoute } from '@tanstack/react-router';
import { LegalPage } from '@/components/legal-page';

export const Route = createFileRoute('/privacy')({ component: Privacy });

function Privacy() {
  return (
    <LegalPage
      title="Privacy Policy"
      summary="This policy explains what Coolbot and Modmail process, why the information is needed, how long it is retained, and the choices available to you."
      relatedHref="/terms"
      relatedLabel="Read the Terms of Service"
    >
      <section>
        <h2>1. Scope and controller</h2>
        <p>
          coolLabs Solutions Kft. (“coolLabs”, “we”, “us”, or “our”) operates Coolbot and Modmail for the official coolLabs Discord community and is the controller for the processing described in this policy.
        </p>
        <p>
          This policy covers the bots, the Coolbot website and documentation, and the private team dashboard. Discord separately processes your account, messages, attachments, and use of its platform under the <a href="https://discord.com/privacy" target="_blank" rel="noreferrer">Discord Privacy Policy</a>.
        </p>
      </section>

      <section>
        <h2>2. Information we process</h2>
        <h3>Discord account and community information</h3>
        <p>
          We process Discord user IDs, display names, avatar URLs, server membership and join information, roles, channels, threads, message IDs, and timestamps when needed for a Coolbot workflow.
        </p>

        <h3>Messages, files, and workflow information</h3>
        <p>
          Coolbot processes message text, edits, replies, links, and attachments in configured channels when required for support workflows, moderation rules, onboarding, honeypot enforcement, or sensitive-information scanning. Support and moderation records may include post ownership, status changes, tags, actions, and links back to Discord messages.
        </p>
        <p>
          Modmail relays messages and attachments between your direct messages and a private Discord forum thread. Before you confirm a new conversation, Coolbot temporarily holds the pending message so it can create the ticket; the temporary copy is deleted after delivery. If you do not confirm, it becomes eligible for deletion after 24 hours and is removed by the next daily cleanup. Coolbot retains ticket metadata such as the participants, direction, attachment count, state, and timestamps, but does not retain a separate transcript or attachment archive in its database.
        </p>

        <h3>Sensitive-information scanning</h3>
        <p>
          The scanner temporarily reads configured messages, text files, and images to detect categories such as public IP addresses, email addresses, private keys, and access tokens. Scanning and optical character recognition run locally inside Coolbot. Message content, attachments, extracted text, and detected values are not sent to a third-party scanning or artificial-intelligence service.
        </p>
        <p>
          Coolbot processes the content only long enough to scan it and send the warning. Detection records store the category and source of a finding, the related user and message link, delivery status, and timestamps. They do not store message content, the detected value, extracted OCR text, or a separate copy of the scanned attachment.
        </p>

        <h3>Contributor and integration information</h3>
        <p>
          Contributor workflows process GitHub usernames, repository contribution information, Discord IDs, role-claim status, and synchronization history. Paging processes the requester's Discord identity, page content, delivery state, and acknowledgement through the configured ntfy service.
        </p>

        <h3>Verification information</h3>
        <p>
          Community verification does not ask you to provide personal details. It does not request your name, email address, phone number, location, date of birth, payment information, product credentials, or identity documents. The verification challenge runs entirely inside Discord and does not redirect you to an external CAPTCHA or identity-verification provider.
        </p>
        <p>
          Coolbot uses only the Discord account information already available through your server membership and interaction, such as your Discord user ID, display name, avatar, join time, verification result, and completion time. The challenge image is stored and processed locally by Coolbot.
        </p>

        <h3>Dashboard information</h3>
        <p>
          Discord OAuth provides an approved team member's user ID, username, display name, and avatar. The dashboard requests only the Discord `identify` OAuth scope. It does not request or receive the person's email address, phone number, password, multi-factor authentication details, billing information, connected accounts, contact list, direct messages, or access to act as that person on Discord.
        </p>
        <p>
          We store a hashed Coolbot dashboard session token, creation time, last-seen time, authorization-check time, and expiration time. This session grants access only to the Coolbot dashboard and is not a Discord account credential.
        </p>

        <h3>Operational information</h3>
        <p>
          We store aggregate metrics and operational records such as command counts, latency, event volume, errors, member totals, verification outcomes, moderation actions, self-role changes, documentation synchronization, and database-maintenance status. These records may contain Discord identifiers and profile details when needed to explain an action.
        </p>
      </section>

      <section>
        <h2>3. Why we process information</h2>
        <p>We process information to:</p>
        <ul>
          <li>Provide support-post, Modmail, verification, onboarding, role, contributor, and paging workflows.</li>
          <li>Protect community members, enforce server rules, detect sensitive information, and investigate abuse.</li>
          <li>Authenticate approved dashboard users and maintain secure sessions.</li>
          <li>Operate, troubleshoot, measure, and improve Coolbot's reliability.</li>
          <li>Comply with legal obligations and respond to valid legal requests.</li>
        </ul>
        <p>
          Under the GDPR, these activities rely primarily on our legitimate interests in operating and protecting the official coolLabs community, performing the service you request when you interact with a workflow, and complying with legal obligations. We balance these interests against the rights of community members and limit processing to configured features and channels.
        </p>
      </section>

      <section>
        <h2>4. How information is shared</h2>
        <p>Information is available only where needed for the relevant workflow:</p>
        <ul>
          <li>Discord receives bot requests and continues to host Discord messages, threads, and attachments.</li>
          <li>Authorized coolLabs team members can access operational information through Discord and the private dashboard.</li>
          <li>GitHub receives contributor synchronization requests for configured public repositories.</li>
          <li>The configured ntfy service processes pages sent by authorized moderators.</li>
          <li>Cloudflare and our hosting providers process information needed to deliver and secure the website and dashboard.</li>
        </ul>
        <p>
          We do not sell personal information, use it for targeted advertising, or provide Coolbot data to data brokers. We may disclose information when required by law or when necessary to protect users, coolLabs, or the public.
        </p>
      </section>

      <section>
        <h2>5. Retention</h2>
        <p>Coolbot runs a daily cleanup for temporary operational datasets:</p>
        <ul>
          <li>Detailed metric samples are retained for 24 hours. Unconfirmed Modmail messages become eligible for deletion after 24 hours.</li>
          <li>Finished pages, activity logs, and expired solved-suggestion records are retained for 30 days.</li>
          <li>Resolved developer-review history, documentation synchronization history, honeypot events, sensitive-detection metadata, automated-response activity, and moderation activity are retained for 90 days.</li>
          <li>Aggregate member history is retained for 120 days.</li>
          <li>Dashboard OAuth states are deleted after expiry. Dashboard sessions expire according to configuration and are currently limited to 90 days.</li>
        </ul>
        <p>
          Active workflow state, support-post records, Modmail ticket metadata, blacklist entries, verification records, contributor records, aggregate command statistics, and configuration may be retained for longer while they remain operationally necessary. Discord retains the Modmail conversation and other content on its platform according to Discord's settings and policies. We may delete records earlier when they are no longer needed.
        </p>
      </section>

      <section>
        <h2>6. Security</h2>
        <p>
          We use access controls, a Discord user-ID allowlist, short-lived OAuth state, PKCE, hashed dashboard session tokens, secure and HTTP-only production cookies, origin validation, restricted bot permissions, and private operational channels. Secrets such as bot tokens and OAuth credentials are kept outside committed configuration.
        </p>
        <p>
          No system can guarantee absolute security. If you expose a credential in Discord, delete it where possible and revoke or rotate it immediately; a Coolbot warning does not make the credential safe again.
        </p>
      </section>

      <section>
        <h2>7. International processing</h2>
        <p>
          Discord, GitHub, Cloudflare, ntfy, and hosting infrastructure may process information outside your country. Where required, we and our providers rely on recognized safeguards for international transfers, such as adequacy decisions or standard contractual clauses.
        </p>
      </section>

      <section>
        <h2>8. Your rights</h2>
        <p>
          Depending on where you live, you may have rights to access, correct, delete, restrict, or object to processing of your personal information, and to receive portable information. You may also withdraw consent where processing relies on consent and complain to your local data-protection authority.
        </p>
        <p>
          Some Discord records cannot be identified or removed without your Discord user ID and relevant message or ticket details. Legal, security, moderation, and fraud-prevention requirements may limit a request. Leaving the server stops future server activity but does not automatically remove records that must still be retained.
        </p>
      </section>

      <section>
        <h2>9. Children</h2>
        <p>
          Coolbot is not intended for anyone who is not old enough to use Discord under Discord's terms or applicable law. We do not knowingly use Coolbot to collect information from children who cannot lawfully use Discord.
        </p>
      </section>

      <section>
        <h2>10. Changes to this policy</h2>
        <p>
          We may update this policy when Coolbot, our providers, retention practices, or legal requirements change. The effective date at the top identifies the current version. Material changes may also be announced through the website or the coolLabs community.
        </p>
      </section>

      <section>
        <h2>11. Contact</h2>
        <p>
          To ask a privacy question or exercise a data-protection right, use the contact options in the <a href="https://coolify.io/docs/contact" target="_blank" rel="noreferrer">coolLabs contact documentation</a>. Include your Discord user ID and enough context to locate the relevant records, but do not send passwords, private keys, or access tokens.
        </p>
      </section>
    </LegalPage>
  );
}
