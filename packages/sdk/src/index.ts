// @trayse/sdk: what an external application needs to use the Trayse
// resolution protocol (product-detail.md §23.4, [Proposed] names).
//
//   API client      ProtocolApi
//   addresses       resolutionAddress, templateAddress, disputeAddress, integratorAddress
//   builders        registerResolution(FromApproval), fileDispute, finalize
//   decoders        fetchResolution, decodeResolutionData, finalResult, decodeEvent
//   verification    verifyTemplateSpec, verifyParameters, verifyEvidence, ...
//   subscriptions   watchResolution
export * from './api';
export * from './addresses';
export * from './instructions';
export * from './accounts';
export * from './verify';
export * from './subscribe';
