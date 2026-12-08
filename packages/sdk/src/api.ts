// Protocol API client (spec §23.2). Types come from the served contract,
// openapi/protocol-v1.json, through `openapi.ts` (regenerate with
// `npx openapi-typescript ../../openapi/protocol-v1.json -o src/openapi.ts
// --default-non-nullable false --empty-objects-unknown`).
// Read operations need no key; write operations take the integrator's key.
import type { components, operations } from './openapi';

type S = components['schemas'];
export type ApiErrorBody = S['Error']['error'];
export type TemplateSummary = S['TemplateSummary'];
export type TemplateDetail = S['TemplateDetail'];
export type FixtureOption = S['FixtureOption'];
export type Options = S['Options'];
export type ApproveRequest = S['ApproveRequest'];
export type ApproveResponse = S['ApproveResponse'];
export type Approval = S['Approval'];
export type PostedResult = S['PostedResult'];
export type ResolutionView = S['Resolution'];
export type ResolutionList = S['ResolutionList'];
export type Evidence = S['Evidence'];
export type DisputeEvidenceResult = S['DisputeEvidenceResult'];
export type DiscloseResult = S['DiscloseResult'];

type QueryOf<O extends keyof operations> = operations[O] extends { parameters: { query?: infer Q } }
  ? NonNullable<Q>
  : never;

export class ProtocolApiError extends Error {
  constructor(
    readonly status: number,
    readonly body: ApiErrorBody,
  ) {
    const fields = body.fields.map((f) => `${f.field}: ${f.reason}`).join('; ');
    super(`${status} ${body.code}: ${body.message}${fields ? ` (${fields})` : ''}`);
  }
}

export class ProtocolApi {
  /**
   * @param baseUrl for example `https://api.trayse.tech/protocol/v1`
   * @param key the integrator's API key, for write operations only
   */
  constructor(
    readonly baseUrl: string,
    private readonly key?: string,
    private readonly fetchImpl: typeof fetch = (...a) => fetch(...a),
  ) {}

  private async call<T>(method: 'GET' | 'POST', path: string, body?: unknown, auth = false): Promise<T> {
    const headers: Record<string, string> = {};
    if (body !== undefined) headers['content-type'] = 'application/json';
    if (auth) {
      if (!this.key) throw new Error(`${method} ${path} needs an integrator key`);
      headers.authorization = `Bearer ${this.key}`;
    }
    const r = await this.fetchImpl(`${this.baseUrl.replace(/\/$/, '')}${path}`, {
      method,
      headers,
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const v = await r.json();
    if (!r.ok) throw new ProtocolApiError(r.status, v.error);
    return v as T;
  }

  templates(filters: QueryOf<'listTemplates'> = {}) {
    return this.call<S['TemplateList']>('GET', `/templates${query(filters)}`);
  }
  template(id: string, version: number) {
    return this.call<TemplateDetail>('GET', `/templates/${encodeURIComponent(id)}/${version}`);
  }
  /** Selectable parameter values, e.g. upcoming fixtures on a date. */
  options(id: string, version: number, filters: QueryOf<'listTemplateOptions'> = {}) {
    return this.call<Options>('GET', `/templates/${encodeURIComponent(id)}/${version}/options${query(filters)}`);
  }
  /**
   * Without `transaction`: validates and quotes (commitments, timing, salt).
   * With the partially signed message: the registrar's co-signature.
   */
  approve(request: ApproveRequest) {
    return this.call<ApproveResponse>('POST', '/registrations/approve', request, true);
  }
  /** Confidential disclosure of a restricted registration's parameters. */
  disclose(address: string, parametersJson: string, salt: string) {
    return this.call<DiscloseResult>('POST', `/registrations/${address}/disclose`, { parameters_json: parametersJson, salt }, true);
  }
  resolutions(filters: QueryOf<'listResolutions'> = {}) {
    return this.call<ResolutionList>('GET', `/resolutions${query(filters)}`);
  }
  resolution(address: string) {
    return this.call<ResolutionView>('GET', `/resolutions/${address}`);
  }
  evidence(address: string) {
    return this.call<Evidence>('GET', `/resolutions/${address}/evidence`);
  }
  /** Stores a dispute document; returns the hash to put in `file_dispute`. */
  disputeEvidence(address: string, document: Record<string, unknown>) {
    return this.call<DisputeEvidenceResult>('POST', `/resolutions/${address}/dispute-evidence`, document, true);
  }
}

function query(params: object) {
  const q = Object.entries(params)
    .filter(([, v]) => v !== undefined && v !== null)
    .map(([k, v]) => `${encodeURIComponent(k)}=${encodeURIComponent(String(v))}`)
    .join('&');
  return q ? `?${q}` : '';
}
