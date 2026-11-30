use reqwest::Client;
use serde_json::json;
use std::sync::Arc;
use tracing::error;

use crate::arch::{
    market_assets::{
        api_data::{account_data::*, price_data::*, utils_data::*},
        api_general::*,
        base_data::*,
    },
    task_execution::task_ws::*,
    traits::{
        conversion::IntoInfraData,
        market_lob::{LobPrivateRest, LobPublicRest, LobWebsocket, MarketLobApi},
    },
};
use crate::errors::{InfraError, InfraResult};

use super::{
    api_key::{OkxKey, read_okx_env_key},
    api_utils::*,
    config_assets::*,
    okx_rest_msg::RestResOkx,
    schemas::rest::{
        account_balance::RestAccountBalOkx, account_config::RestAccountConfigOkx,
        account_positions::RestAccountPosOkx, account_set_leverage::RestAccountSetLeverageOkx,
        account_set_position_mode::RestAccountSetPositionModeOkx,
        asset_balances::RestAssetBalanceOkx, asset_currencies::RestAssetCurrencyOkx,
        asset_deposit_address::RestAssetDepositAddressOkx,
        asset_deposit_history::RestAssetDepositHistoryOkx, asset_transfer::RestAssetTransferOkx,
        asset_transfer_state::RestAssetTransferStateOkx, asset_withdrawal::RestAssetWithdrawalOkx,
        asset_withdrawal_history::RestAssetWithdrawalHistoryOkx, candle::RestCandleOkx,
        ct_current_lead_traders::RestLeadtraderOkx,
        ct_public_current_subpositions::RestSubPositionOkx,
        ct_public_lead_trader_stats::RestPubLeadTraderStatsOkx,
        ct_public_lead_traders::RestPubLeadTradersOkx,
        ct_public_subpositions_history::RestSubPositionHistoryOkx,
        funding_rate::RestFundingRateOkx, funding_rate_history::RestFundingRateHistoryOkx,
        mark_price::RestMarkPriceOkx, market_ticker::RestMarketTickerOkx,
        order_history::RestOrderHistoryOkx, orderbook::RestOrderBookOkx,
        price_limit::RestPriceLimitOkx, public_instruments::RestInstrumentsOkx,
        trade_order::RestOrderAckOkx,
    },
};

const OPEN_ORDERS_PAGE_LIMIT: u32 = 100;
const OKX_BATCH_ORDER_LIMIT: usize = 20;

#[derive(Clone, Debug)]
pub struct OkxCli {
    pub client: Arc<Client>,
    pub api_key: Option<OkxKey>,
}

impl Default for OkxCli {
    fn default() -> Self {
        Self::new(Arc::new(Client::new()))
    }
}

impl MarketLobApi for OkxCli {}

impl LobPublicRest for OkxCli {
    async fn get_tickers(
        &self,
        insts: Option<&[String]>,
        inst_type: Option<InstrumentType>,
    ) -> InfraResult<Vec<TickerData>> {
        self._get_tickers(insts, inst_type).await
    }

    async fn get_mark_prices(
        &self,
        insts: Option<&[String]>,
        inst_type: Option<InstrumentType>,
    ) -> InfraResult<Vec<MarkPriceData>> {
        self._get_mark_prices(insts, inst_type).await
    }

    async fn get_candles(
        &self,
        inst: &str,
        inst_type: InstrumentType,
        interval: CandleParam,
        limit: Option<u32>,
        start_time_us: Option<u64>,
        end_time_us: Option<u64>,
    ) -> InfraResult<Vec<CandleData>> {
        self._get_candles(inst, inst_type, interval, limit, start_time_us, end_time_us)
            .await
    }

    async fn get_orderbook(
        &self,
        inst: &str,
        inst_type: InstrumentType,
        depth: usize,
    ) -> InfraResult<OrderBookData> {
        self._get_orderbook(inst, inst_type, depth).await
    }

    async fn get_instrument_info(
        &self,
        inst_type: InstrumentType,
    ) -> InfraResult<Vec<InstrumentInfo>> {
        self._get_instrument_info(inst_type).await
    }
}

impl LobPrivateRest for OkxCli {
    fn init_api_key(&mut self) {
        match read_okx_env_key() {
            Ok(okx_key) => {
                self.api_key = Some(okx_key);
            },
            Err(e) => {
                error!("Failed to read OKX env key: {:?}", e);
            },
        };
    }

    async fn place_order(&self, order_params: OrderParams) -> InfraResult<OrderAckData> {
        self._place_order(order_params).await
    }

    async fn place_orders(&self, order_params: Vec<OrderParams>) -> InfraResult<Vec<OrderAckData>> {
        self._place_orders(order_params).await
    }

    async fn cancel_order(
        &self,
        inst: &str,
        order_id: Option<&str>,
        cli_order_id: Option<&str>,
    ) -> InfraResult<OrderAckData> {
        self._cancel_order(inst, order_id, cli_order_id).await
    }

    async fn cancel_orders(
        &self,
        cancel_params: Vec<CancelOrderParams>,
    ) -> InfraResult<Vec<OrderAckData>> {
        self._cancel_orders(cancel_params).await
    }

    async fn get_open_orders(
        &self,
        inst: &str,
        limit: Option<u32>,
    ) -> InfraResult<Vec<OrderDetailData>> {
        self._get_open_orders(inst, limit).await
    }

    async fn get_balance(&self, assets: Option<&[String]>) -> InfraResult<Vec<BalanceData>> {
        self._get_balance(assets).await
    }

    async fn get_positions(&self, insts: Option<&[String]>) -> InfraResult<Vec<PositionData>> {
        self._get_positions(insts).await
    }

    async fn get_order(&self, inst: &str, order_id: &str) -> InfraResult<OrderDetailData> {
        self._get_order(inst, order_id).await
    }

    async fn get_order_history(
        &self,
        inst: &str,
        inst_type: Option<InstrumentType>,
        start_time_us: Option<u64>,
        end_time_us: Option<u64>,
        limit: Option<u32>,
    ) -> InfraResult<Vec<OrderDetailData>> {
        self._get_order_history(inst, inst_type, start_time_us, end_time_us, limit)
            .await
    }
}

impl LobWebsocket for OkxCli {
    async fn get_public_sub_msg(
        &self,
        channel: &WsChannel,
        insts: Option<&[String]>,
    ) -> InfraResult<String> {
        self._get_public_sub_msg(channel, insts)
    }

    async fn get_private_sub_msg(&self, channel: &WsChannel) -> InfraResult<String> {
        self._get_private_sub_msg(channel)
    }

    async fn get_public_connect_msg(&self, channel: &WsChannel) -> InfraResult<String> {
        self._get_public_connect_msg(channel)
    }

    async fn get_private_connect_msg(&self, _channel: &WsChannel) -> InfraResult<String> {
        Ok(OKX_WS_PRI.into())
    }
}

impl OkxCli {
    pub fn new(shared_client: Arc<Client>) -> Self {
        Self {
            client: shared_client,
            api_key: None,
        }
    }

    pub fn ws_login_msg(&self) -> InfraResult<String> {
        let api_key = self
            .api_key
            .as_ref()
            .ok_or(InfraError::ApiCliNotInitialized)?;

        let timestamp = get_okx_timestamp();
        let raw_sign = format!("{}{}", timestamp, OKX_WS_LOGIN);
        let signature = api_key.sign(raw_sign, timestamp.clone())?;

        let msg = json!({
            "op": "login",
            "args": [{
                "apiKey": api_key.api_key,
                "passphrase": api_key.passphrase,
                "timestamp": timestamp,
                "sign": signature.signature
            }]
        });

        Ok(msg.to_string())
    }

    pub async fn get_open_orders_raw(
        &self,
        req: OkxOpenOrdersReq,
    ) -> InfraResult<Vec<RestOrderHistoryOkx>> {
        let body = req.to_query_body();
        let res: RestResOkx<RestOrderHistoryOkx> = self
            .api_key
            .as_ref()
            .ok_or(InfraError::ApiCliNotInitialized)?
            .send_signed_request(
                &self.client,
                RequestMethod::Get,
                body,
                OKX_BASE_URL,
                OKX_TRADE_ORDERS_PENDING,
            )
            .await?;

        res.into_vec()
    }

    pub async fn get_order_history_raw(
        &self,
        req: OkxOrderHistoryReq,
    ) -> InfraResult<Vec<RestOrderHistoryOkx>> {
        if req.inst_type.trim().is_empty() {
            return Err(InfraError::ApiCliError(
                "OKX order history requires instType".into(),
            ));
        }

        let body = req.to_query_body();
        let res: RestResOkx<RestOrderHistoryOkx> = self
            .api_key
            .as_ref()
            .ok_or(InfraError::ApiCliNotInitialized)?
            .send_signed_request(
                &self.client,
                RequestMethod::Get,
                body,
                OKX_BASE_URL,
                OKX_TRADE_ORDERS_HISTORY,
            )
            .await?;

        res.into_vec()
    }

    pub async fn get_order_raw(&self, req: OkxOrderReq) -> InfraResult<RestOrderHistoryOkx> {
        if req.inst_id.trim().is_empty() {
            return Err(InfraError::ApiCliError(
                "OKX order detail requires instId".into(),
            ));
        }
        let has_ord_id = req
            .ord_id
            .as_deref()
            .is_some_and(|id| !id.trim().is_empty());
        let has_cl_ord_id = req
            .cl_ord_id
            .as_deref()
            .is_some_and(|id| !id.trim().is_empty());
        if !has_ord_id && !has_cl_ord_id {
            return Err(InfraError::ApiCliError(
                "OKX order detail requires ordId or clOrdId".into(),
            ));
        }

        let body = req.to_query_body();
        let res: RestResOkx<RestOrderHistoryOkx> = self
            .api_key
            .as_ref()
            .ok_or(InfraError::ApiCliNotInitialized)?
            .send_signed_request(
                &self.client,
                RequestMethod::Get,
                body,
                OKX_BASE_URL,
                OKX_TRADE_ORDER,
            )
            .await?;

        res.into_one()
    }

    pub async fn get_positions_raw(
        &self,
        insts: Option<&[String]>,
    ) -> InfraResult<Vec<RestAccountPosOkx>> {
        let body = match insts {
            Some(ids) if !ids.is_empty() => {
                let okx_ids: Vec<String> = ids.iter().map(|s| cli_perp_to_okx_inst(s)).collect();
                json!({ "instId": okx_ids.join(",") }).to_string()
            },
            _ => "{}".into(),
        };

        let res: RestResOkx<RestAccountPosOkx> = self
            .api_key
            .as_ref()
            .ok_or(InfraError::ApiCliNotInitialized)?
            .send_signed_request(
                &self.client,
                RequestMethod::Get,
                body,
                OKX_BASE_URL,
                OKX_ACCOUNT_POSITIONS,
            )
            .await?;

        res.into_vec()
    }

    pub async fn get_account_config(&self) -> InfraResult<Vec<RestAccountConfigOkx>> {
        let res: RestResOkx<RestAccountConfigOkx> = self
            .api_key
            .as_ref()
            .ok_or(InfraError::ApiCliNotInitialized)?
            .send_signed_request(
                &self.client,
                RequestMethod::Get,
                "{}".into(),
                OKX_BASE_URL,
                OKX_ACCOUNT_CONFIG,
            )
            .await?;

        res.into_vec()
    }

    pub async fn set_position_mode(
        &self,
        hedge_mode: bool,
    ) -> InfraResult<RestAccountSetPositionModeOkx> {
        let pos_mode = if hedge_mode {
            "long_short_mode"
        } else {
            "net_mode"
        };
        let body = json!({ "posMode": pos_mode }).to_string();

        let res: RestResOkx<RestAccountSetPositionModeOkx> = self
            .api_key
            .as_ref()
            .ok_or(InfraError::ApiCliNotInitialized)?
            .send_signed_request(
                &self.client,
                RequestMethod::Post,
                body,
                OKX_BASE_URL,
                OKX_ACCOUNT_SET_POSITION_MODE,
            )
            .await?;

        let data = res
            .into_vec()?
            .into_iter()
            .next()
            .ok_or(InfraError::ApiCliError(
                "No OKX position mode data returned".into(),
            ))?;

        Ok(data)
    }

    pub async fn set_leverage(
        &self,
        inst: &str,
        leverage: u32,
        margin_mode: MarginMode,
    ) -> InfraResult<RestAccountSetLeverageOkx> {
        if leverage == 0 {
            return Err(InfraError::ApiCliError(
                "OKX leverage must be greater than 0".into(),
            ));
        }

        let mgn_mode = match margin_mode {
            MarginMode::Cross => "cross",
            MarginMode::Isolated => "isolated",
            MarginMode::Unknown => {
                return Err(InfraError::ApiCliError(
                    "Unknown margin mode for OKX set_leverage".into(),
                ));
            },
        };

        let body = json!({
            "instId": cli_perp_to_okx_inst(inst),
            "lever": leverage.to_string(),
            "mgnMode": mgn_mode,
        })
        .to_string();

        let res: RestResOkx<RestAccountSetLeverageOkx> = self
            .api_key
            .as_ref()
            .ok_or(InfraError::ApiCliNotInitialized)?
            .send_signed_request(
                &self.client,
                RequestMethod::Post,
                body,
                OKX_BASE_URL,
                OKX_ACCOUNT_SET_LEVERAGE,
            )
            .await?;

        let data = res
            .into_vec()?
            .into_iter()
            .next()
            .ok_or(InfraError::ApiCliError(
                "No OKX leverage data returned".into(),
            ))?;

        Ok(data)
    }

    pub async fn get_asset_currencies(
        &self,
        ccys: Option<&[String]>,
    ) -> InfraResult<Vec<RestAssetCurrencyOkx>> {
        let body = match ccys {
            Some(list) if !list.is_empty() => {
                let upper: Vec<String> = list.iter().map(|s| s.to_ascii_uppercase()).collect();
                json!({ "ccy": upper.join(",") }).to_string()
            },
            _ => "{}".into(),
        };

        let res: RestResOkx<RestAssetCurrencyOkx> = self
            .api_key
            .as_ref()
            .ok_or(InfraError::ApiCliNotInitialized)?
            .send_signed_request(
                &self.client,
                RequestMethod::Get,
                body,
                OKX_BASE_URL,
                OKX_ASSET_CURRENCIES,
            )
            .await?;

        res.into_vec()
    }

    pub async fn get_asset_balances(
        &self,
        ccys: Option<&[String]>,
    ) -> InfraResult<Vec<RestAssetBalanceOkx>> {
        let body = match ccys {
            Some(list) if !list.is_empty() => {
                let upper: Vec<String> = list.iter().map(|s| s.to_ascii_uppercase()).collect();
                json!({ "ccy": upper.join(",") }).to_string()
            },
            _ => "{}".into(),
        };

        let res: RestResOkx<RestAssetBalanceOkx> = self
            .api_key
            .as_ref()
            .ok_or(InfraError::ApiCliNotInitialized)?
            .send_signed_request(
                &self.client,
                RequestMethod::Get,
                body,
                OKX_BASE_URL,
                OKX_ASSET_BALANCES,
            )
            .await?;

        res.into_vec()
    }

    pub async fn get_asset_deposit_address(
        &self,
        ccy: &str,
    ) -> InfraResult<Vec<RestAssetDepositAddressOkx>> {
        let body = json!({ "ccy": ccy.to_ascii_uppercase() }).to_string();

        let res: RestResOkx<RestAssetDepositAddressOkx> = self
            .api_key
            .as_ref()
            .ok_or(InfraError::ApiCliNotInitialized)?
            .send_signed_request(
                &self.client,
                RequestMethod::Get,
                body,
                OKX_BASE_URL,
                OKX_ASSET_DEPOSIT_ADDRESS,
            )
            .await?;

        res.into_vec()
    }

    pub async fn get_asset_deposit_history(
        &self,
        req: OkxAssetDepositHistoryReq,
    ) -> InfraResult<Vec<RestAssetDepositHistoryOkx>> {
        let body = req.to_query_body();

        let res: RestResOkx<RestAssetDepositHistoryOkx> = self
            .api_key
            .as_ref()
            .ok_or(InfraError::ApiCliNotInitialized)?
            .send_signed_request(
                &self.client,
                RequestMethod::Get,
                body,
                OKX_BASE_URL,
                OKX_ASSET_DEPOSIT_HISTORY,
            )
            .await?;

        res.into_vec()
    }

    pub async fn asset_transfer(
        &self,
        req: OkxAssetTransferReq,
    ) -> InfraResult<RestAssetTransferOkx> {
        let body = req.to_json_body();

        let res: RestResOkx<RestAssetTransferOkx> = self
            .api_key
            .as_ref()
            .ok_or(InfraError::ApiCliNotInitialized)?
            .send_signed_request(
                &self.client,
                RequestMethod::Post,
                body,
                OKX_BASE_URL,
                OKX_ASSET_TRANSFER,
            )
            .await?;

        let data = res
            .into_vec()?
            .into_iter()
            .next()
            .ok_or(InfraError::ApiCliError(
                "No OKX asset transfer data returned".into(),
            ))?;

        Ok(data)
    }

    pub async fn get_asset_withdrawal_history(
        &self,
        req: OkxAssetWithdrawalHistoryReq,
    ) -> InfraResult<Vec<RestAssetWithdrawalHistoryOkx>> {
        let body = req.to_query_body();

        let res: RestResOkx<RestAssetWithdrawalHistoryOkx> = self
            .api_key
            .as_ref()
            .ok_or(InfraError::ApiCliNotInitialized)?
            .send_signed_request(
                &self.client,
                RequestMethod::Get,
                body,
                OKX_BASE_URL,
                OKX_ASSET_WITHDRAWAL_HISTORY,
            )
            .await?;

        res.into_vec()
    }

    pub async fn asset_withdrawal(
        &self,
        req: OkxAssetWithdrawalReq,
    ) -> InfraResult<RestAssetWithdrawalOkx> {
        let body = req.to_json_body();

        let res: RestResOkx<RestAssetWithdrawalOkx> = self
            .api_key
            .as_ref()
            .ok_or(InfraError::ApiCliNotInitialized)?
            .send_signed_request(
                &self.client,
                RequestMethod::Post,
                body,
                OKX_BASE_URL,
                OKX_ASSET_WITHDRAWAL,
            )
            .await?;

        let data = res
            .into_vec()?
            .into_iter()
            .next()
            .ok_or(InfraError::ApiCliError(
                "No OKX asset withdrawal data returned".into(),
            ))?;

        Ok(data)
    }

    pub async fn get_asset_transfer_state(
        &self,
        trans_id: Option<&str>,
        client_id: Option<&str>,
        transfer_type: Option<&str>,
    ) -> InfraResult<Vec<RestAssetTransferStateOkx>> {
        if trans_id.is_none() && client_id.is_none() {
            return Err(InfraError::ApiCliError(
                "OKX asset/transfer-state requires either transId or clientId".into(),
            ));
        }

        let mut body = json!({});
        if let Some(t) = trans_id {
            body["transId"] = json!(t);
        }
        if let Some(c) = client_id {
            body["clientId"] = json!(c);
        }
        if let Some(t) = transfer_type {
            body["type"] = json!(t);
        }

        let res: RestResOkx<RestAssetTransferStateOkx> = self
            .api_key
            .as_ref()
            .ok_or(InfraError::ApiCliNotInitialized)?
            .send_signed_request(
                &self.client,
                RequestMethod::Get,
                body.to_string(),
                OKX_BASE_URL,
                OKX_ASSET_TRANSFER_STATE,
            )
            .await?;

        res.into_vec()
    }

    pub async fn get_current_lead_traders(
        &self,
        inst_type: Option<InstrumentType>,
    ) -> InfraResult<Vec<RestLeadtraderOkx>> {
        let inst_type_str = match inst_type.unwrap_or(InstrumentType::Perpetual) {
            InstrumentType::Spot => "SPOT",
            InstrumentType::Futures => "FUTURES",
            InstrumentType::Perpetual => "SWAP",
            InstrumentType::Options => "OPTION",
            InstrumentType::Unknown => {
                return Err(InfraError::ApiCliError("Unknown instrument type".into()));
            },
        };

        let body = json!({
            "instType": inst_type_str,
        })
        .to_string();

        let res: RestResOkx<RestLeadtraderOkx> = self
            .api_key
            .as_ref()
            .ok_or(InfraError::ApiCliNotInitialized)?
            .send_signed_request(
                &self.client,
                RequestMethod::Get,
                body,
                OKX_BASE_URL,
                OKX_CT_CURRENT_LEADTRADERS,
            )
            .await?;

        res.into_vec()
    }

    pub async fn get_public_lead_traders(
        &self,
        query: OkxPublicLeadTradersReq,
    ) -> InfraResult<RestPubLeadTradersOkx> {
        let inst_type_str = match query.inst_type.unwrap_or(InstrumentType::Perpetual) {
            InstrumentType::Spot => "SPOT",
            InstrumentType::Futures => "FUTURES",
            InstrumentType::Perpetual => "SWAP",
            InstrumentType::Options => "OPTION",
            InstrumentType::Unknown => {
                return Err(InfraError::ApiCliError("Unknown instrument type".into()));
            },
        };

        let mut url = format!(
            "{}{}?instType={}",
            OKX_BASE_URL, OKX_CT_PUBLIC_LEADTRADERS, inst_type_str,
        );

        if let Some(sort) = query.sort_type {
            url.push_str(&format!("&sortType={}", sort));
        }
        if let Some(state) = query.state {
            url.push_str(&format!("&state={}", state));
        }
        if let Some(days) = query.min_lead_days {
            url.push_str(&format!("&minLeadDays={}", days));
        }
        if let Some(min_assets) = query.min_assets {
            url.push_str(&format!("&minAssets={}", min_assets));
        }
        if let Some(max_assets) = query.max_assets {
            url.push_str(&format!("&maxAssets={}", max_assets));
        }
        if let Some(min_aum) = query.min_aum {
            url.push_str(&format!("&minAum={}", min_aum));
        }
        if let Some(max_aum) = query.max_aum {
            url.push_str(&format!("&maxAum={}", max_aum));
        }
        if let Some(data_ver) = query.data_ver {
            url.push_str(&format!("&dataVer={}", data_ver));
        }
        if let Some(page) = query.page {
            url.push_str(&format!("&page={}", page));
        }
        if let Some(limit) = query.limit {
            url.push_str(&format!("&limit={}", limit));
        }

        let response = self.client.get(url).send().await?;
        let res: RestResOkx<RestPubLeadTradersOkx> =
            parse_json_response("Okx public_lead_traders", response).await?;

        let data = res
            .into_vec()?
            .into_iter()
            .next()
            .ok_or(InfraError::ApiCliError(
                "No public lead traders data returned".into(),
            ))?;

        Ok(data)
    }

    pub async fn get_public_lead_trader_stats(
        &self,
        unique_code: &str,
        last_days: u64,
        inst_type: Option<InstrumentType>,
    ) -> InfraResult<Vec<RestPubLeadTraderStatsOkx>> {
        let inst_type_str = match inst_type.unwrap_or(InstrumentType::Perpetual) {
            InstrumentType::Spot => "SPOT",
            InstrumentType::Futures => "FUTURES",
            InstrumentType::Perpetual => "SWAP",
            InstrumentType::Options => "OPTION",
            InstrumentType::Unknown => {
                return Err(InfraError::ApiCliError("Unknown instrument type".into()));
            },
        };

        let url = format!(
            "{}{}?uniqueCode={}&instType={}&lastDays={}",
            OKX_BASE_URL, OKX_CT_PUBLIC_LEADTRADER_STATS, unique_code, inst_type_str, last_days,
        );

        let response = self.client.get(url).send().await?;
        let res: RestResOkx<RestPubLeadTraderStatsOkx> =
            parse_json_response("Okx public_lead_trader_stats", response).await?;

        res.into_vec()
    }

    pub async fn get_lead_trader_subpositions(
        &self,
        unique_code: &str,
        inst_type: Option<InstrumentType>,
        limit: Option<u32>,
    ) -> InfraResult<Vec<RestSubPositionOkx>> {
        let inst_type_str = match inst_type.unwrap_or(InstrumentType::Perpetual) {
            InstrumentType::Spot => "SPOT",
            InstrumentType::Futures => "FUTURES",
            InstrumentType::Perpetual => "SWAP",
            InstrumentType::Options => "OPTION",
            InstrumentType::Unknown => {
                return Err(InfraError::ApiCliError("Unknown instrument type".into()));
            },
        };

        let mut url = format!(
            "{}{}?uniqueCode={}&instType={}",
            OKX_BASE_URL, OKX_CT_LEADTRADER_SUBPOSITIONS, unique_code, inst_type_str,
        );

        if let Some(l) = limit {
            url.push_str(&format!("&limit={}", l));
        }

        let response = self.client.get(url).send().await?;
        let res: RestResOkx<RestSubPositionOkx> =
            parse_json_response("Okx lead_trader_subpositions", response).await?;

        res.into_vec()
    }

    pub async fn get_lead_trader_subpositions_history(
        &self,
        unique_code: &str,
        inst_type: Option<InstrumentType>,
        limit: Option<u32>,
        before: Option<&str>,
        after: Option<&str>,
    ) -> InfraResult<Vec<RestSubPositionHistoryOkx>> {
        let inst_type_str = match inst_type.unwrap_or(InstrumentType::Perpetual) {
            InstrumentType::Spot => "SPOT",
            InstrumentType::Futures => "FUTURES",
            InstrumentType::Perpetual => "SWAP",
            InstrumentType::Options => "OPTION",
            InstrumentType::Unknown => {
                return Err(InfraError::ApiCliError("Unknown instrument type".into()));
            },
        };

        let mut url = format!(
            "{}{}?uniqueCode={}&instType={}",
            OKX_BASE_URL, OKX_CT_LEADTRADER_SUBPOSITIONS_HISTORY, unique_code, inst_type_str,
        );

        if let Some(l) = limit {
            url.push_str(&format!("&limit={}", l));
        }
        if let Some(b) = before {
            url.push_str(&format!("&before={}", b));
        }
        if let Some(a) = after {
            url.push_str(&format!("&after={}", a));
        }

        let response = self.client.get(url).send().await?;
        let res: RestResOkx<RestSubPositionHistoryOkx> =
            parse_json_response("Okx lead_trader_subpositions_history", response).await?;

        res.into_vec()
    }

    pub async fn get_funding_rate_info(
        &self,
        inst: Option<&str>,
    ) -> InfraResult<Vec<FundingRateInfo>> {
        let inst_id = inst
            .map(cli_perp_to_okx_inst)
            .unwrap_or_else(|| "ANY".to_string());

        let url = format!(
            "{}{}?instId={}",
            OKX_BASE_URL, OKX_PUBLIC_FUNDING_RATE, inst_id
        );

        let response = self.client.get(url).send().await?;
        let res: RestResOkx<RestFundingRateOkx> =
            parse_json_response("Okx funding_rate_info", response).await?;

        let data = res
            .into_vec()?
            .into_iter()
            .map(FundingRateInfo::from)
            .collect();

        Ok(data)
    }

    pub async fn get_funding_rate_live(
        &self,
        inst: Option<&str>,
    ) -> InfraResult<Vec<FundingRateData>> {
        let inst_id = inst
            .map(cli_perp_to_okx_inst)
            .unwrap_or_else(|| "ANY".to_string());

        let url = format!(
            "{}{}?instId={}",
            OKX_BASE_URL, OKX_PUBLIC_FUNDING_RATE, inst_id
        );

        let response = self.client.get(url).send().await?;
        let res: RestResOkx<RestFundingRateOkx> =
            parse_json_response("Okx funding_rate_live", response).await?;

        let data = res
            .into_vec()?
            .into_iter()
            .map(FundingRateData::from)
            .collect();

        Ok(data)
    }

    pub async fn get_funding_rate_history(
        &self,
        inst: &str,
        limit: Option<u32>,
        before_ms: Option<u64>,
        after_ms: Option<u64>,
    ) -> InfraResult<Vec<FundingRateData>> {
        let mut params = vec![format!("instId={}", cli_perp_to_okx_inst(inst))];
        if let Some(l) = limit {
            params.push(format!("limit={}", l));
        }
        if let Some(b) = before_ms {
            params.push(format!("before={}", b));
        }
        if let Some(a) = after_ms {
            params.push(format!("after={}", a));
        }

        let url = format!(
            "{}{}?{}",
            OKX_BASE_URL,
            OKX_PUBLIC_FUNDING_RATE_HISTORY,
            params.join("&")
        );

        let response = self.client.get(url).send().await?;
        let res: RestResOkx<RestFundingRateHistoryOkx> =
            parse_json_response("Okx funding_rate_history", response).await?;

        let data = res
            .into_vec()?
            .into_iter()
            .map(FundingRateData::from)
            .collect();

        Ok(data)
    }

    pub async fn get_price_limit(&self, inst: &str) -> InfraResult<Vec<RestPriceLimitOkx>> {
        let url = format!(
            "{}{}?instId={}",
            OKX_BASE_URL,
            OKX_PUBLIC_PRICE_LIMIT,
            cli_perp_to_okx_inst(inst)
        );

        let response = self.client.get(url).send().await?;
        let res: RestResOkx<RestPriceLimitOkx> =
            parse_json_response("Okx price_limit", response).await?;

        res.into_vec()
    }

    pub async fn get_mark_prices_raw(
        &self,
        inst_type: Option<InstrumentType>,
    ) -> InfraResult<Vec<RestMarkPriceOkx>> {
        let inst_type_str = match inst_type.unwrap_or(InstrumentType::Perpetual) {
            InstrumentType::Futures => "FUTURES",
            InstrumentType::Perpetual => "SWAP",
            _ => {
                return Err(InfraError::ApiCliError("Unknown instrument type".into()));
            },
        };

        let url = format!(
            "{}{}?instType={}",
            OKX_BASE_URL, OKX_PUBLIC_MARK_PRICE, inst_type_str
        );

        let response = self.client.get(url).send().await?;
        let res: RestResOkx<RestMarkPriceOkx> =
            parse_json_response("Okx mark_price", response).await?;

        res.into_vec()
    }

    async fn _get_tickers(
        &self,
        insts: Option<&[String]>,
        inst_type: Option<InstrumentType>,
    ) -> InfraResult<Vec<TickerData>> {
        let inst_type_str = match inst_type.unwrap_or(InstrumentType::Perpetual) {
            InstrumentType::Spot => "SPOT",
            InstrumentType::Futures => "FUTURES",
            InstrumentType::Perpetual => "SWAP",
            InstrumentType::Options => "OPTION",
            InstrumentType::Unknown => {
                return Err(InfraError::ApiCliError("Unknown instrument type".into()));
            },
        };

        let url = format!(
            "{}{}?instType={}",
            OKX_BASE_URL, OKX_MARKET_TICKERS, inst_type_str
        );
        let response = self.client.get(url).send().await?;
        let res: RestResOkx<RestMarketTickerOkx> =
            parse_json_response("Okx tickers", response).await?;

        let data = res
            .into_vec()?
            .into_iter()
            .filter(|t| match insts {
                Some(list) => list.contains(&okx_inst_to_cli(&t.instId)), // BTC-USDT
                None => true,
            })
            .map(TickerData::from)
            .collect();

        Ok(data)
    }

    async fn _get_mark_prices(
        &self,
        insts: Option<&[String]>,
        inst_type: Option<InstrumentType>,
    ) -> InfraResult<Vec<MarkPriceData>> {
        let data = self
            .get_mark_prices_raw(inst_type)
            .await?
            .into_iter()
            .filter(|m| match insts {
                Some(list) => list.contains(&okx_inst_to_cli(&m.instId)),
                None => true,
            })
            .map(MarkPriceData::from)
            .collect();

        Ok(data)
    }

    async fn _get_candles(
        &self,
        inst: &str,
        inst_type: InstrumentType,
        interval: CandleParam,
        limit: Option<u32>,
        start_time_us: Option<u64>,
        end_time_us: Option<u64>,
    ) -> InfraResult<Vec<CandleData>> {
        let mut params = vec![
            format!("instId={}", cli_inst_to_okx_inst(inst, &inst_type)?),
            format!("bar={}", okx_candle_interval(&interval)),
        ];
        if let Some(limit) = limit {
            params.push(format!("limit={limit}"));
        }
        if let Some(start_time_us) = start_time_us {
            params.push(format!("before={}", start_time_us / 1_000));
        }
        if let Some(end_time_us) = end_time_us {
            params.push(format!("after={}", end_time_us / 1_000));
        }

        let url = format!(
            "{}{}?{}",
            OKX_BASE_URL,
            OKX_MARKET_CANDLES,
            params.join("&")
        );

        let response = self.client.get(url).send().await?;
        let res: RestResOkx<RestCandleOkx> = parse_json_response("Okx candles", response).await?;

        let mut data: Vec<CandleData> = res
            .into_vec()?
            .into_iter()
            .map(|entry| entry.into_candle_data(inst))
            .filter(|entry| start_time_us.is_none_or(|start| entry.timestamp >= start))
            .filter(|entry| end_time_us.is_none_or(|end| entry.timestamp <= end))
            .collect();
        data.sort_by_key(|candle| candle.timestamp);

        Ok(data)
    }

    async fn _get_orderbook(
        &self,
        inst: &str,
        inst_type: InstrumentType,
        depth: usize,
    ) -> InfraResult<OrderBookData> {
        let mut params = vec![format!(
            "instId={}",
            cli_inst_to_okx_inst(inst, &inst_type)?
        )];
        if depth > 0 {
            if depth > 400 {
                return Err(InfraError::ApiCliError(format!(
                    "OKX orderbook supports at most 400 levels: {}",
                    depth
                )));
            }
            params.push(format!("sz={depth}"));
        }

        let url = format!("{}{}?{}", OKX_BASE_URL, OKX_MARKET_BOOKS, params.join("&"));
        let response = self.client.get(url).send().await?;
        let res: RestResOkx<RestOrderBookOkx> =
            parse_json_response("Okx orderbook", response).await?;

        res.into_vec()?
            .into_iter()
            .next()
            .map(|entry| entry.into_orderbook_data(inst))
            .ok_or_else(|| InfraError::ApiCliError("No OKX orderbook data returned".into()))
    }

    async fn _get_instrument_info(
        &self,
        inst_type: InstrumentType,
    ) -> InfraResult<Vec<InstrumentInfo>> {
        let inst_type_str = match inst_type {
            InstrumentType::Spot => "SPOT",
            InstrumentType::Futures => "FUTURES",
            InstrumentType::Perpetual => "SWAP",
            InstrumentType::Options => "OPTION",
            InstrumentType::Unknown => {
                return Err(InfraError::ApiCliError("Unknown instrument type".into()));
            },
        };

        let url = format!(
            "{}{}?&instType={}",
            OKX_BASE_URL, OKX_PUBLIC_INSTRUMENTS, inst_type_str,
        );

        let response = self.client.get(url).send().await?;
        let res: RestResOkx<RestInstrumentsOkx> =
            parse_json_response("Okx instrument_info", response).await?;

        let data: Vec<InstrumentInfo> = res
            .into_vec()?
            .into_iter()
            .map(InstrumentInfo::from)
            .collect();

        Ok(data)
    }

    async fn _place_order(&self, order_params: OrderParams) -> InfraResult<OrderAckData> {
        order_params.validate_side_and_type()?;

        let mut body = json!({
            "instId": cli_perp_to_okx_inst(&order_params.inst),
            "side": match order_params.side {
                OrderSide::BUY => "buy",
                OrderSide::SELL => "sell",
                _ => unreachable!("validate_side_and_type rejects OrderSide::Unknown"),
            },
            "sz": order_params.size,
            "ordType": match order_params.order_type {
                OrderType::Limit => "limit",
                OrderType::Market => "market",
                OrderType::PostOnly => "post_only",
                OrderType::Fok => "fok",
                OrderType::Ioc => "ioc",
                OrderType::Unknown => "market",
            },
        });

        if let Some(price) = order_params.price {
            body["px"] = json!(price);
        }

        if let Some(reduce_only) = order_params.reduce_only {
            body["reduceOnly"] = json!(reduce_only);
        }

        if let Some(td_mode) = order_params.margin_mode {
            body["tdMode"] = json!(match td_mode {
                MarginMode::Isolated => "isolated",
                MarginMode::Cross => "cross",
                MarginMode::Unknown => "isolated",
            });
        }

        if let Some(pos_side) = order_params.position_side {
            body["posSide"] = json!(match pos_side {
                PositionSide::Long => "long",
                PositionSide::Short => "short",
                PositionSide::Both => "net",
                PositionSide::Unknown => "net",
            });
        }

        if let Some(cl_id) = order_params.client_order_id {
            body["clOrdId"] = json!(cl_id);
        }

        for (k, v) in order_params.extra {
            body[k] = json!(v);
        }

        let res: RestResOkx<RestOrderAckOkx> = self
            .api_key
            .as_ref()
            .ok_or(InfraError::ApiCliNotInitialized)?
            .send_signed_request(
                &self.client,
                RequestMethod::Post,
                body.to_string(),
                OKX_BASE_URL,
                OKX_TRADE_ORDER,
            )
            .await?;

        let data: OrderAckData = res
            .into_vec()?
            .into_iter()
            .map(OrderAckData::from)
            .next()
            .ok_or(InfraError::ApiCliError("No order ack data returned".into()))?;

        Ok(data)
    }

    async fn _place_orders(
        &self,
        order_params: Vec<OrderParams>,
    ) -> InfraResult<Vec<OrderAckData>> {
        if order_params.is_empty() {
            return Ok(Vec::new());
        }
        if order_params.len() > OKX_BATCH_ORDER_LIMIT {
            return Err(InfraError::ApiCliError(format!(
                "OKX batch place supports at most {OKX_BATCH_ORDER_LIMIT} orders"
            )));
        }

        let orders = order_params
            .iter()
            .map(RestBatchOrderParamsOkx::try_from)
            .collect::<InfraResult<Vec<_>>>()?;
        let res: RestResOkx<RestOrderAckOkx> = self
            .api_key
            .as_ref()
            .ok_or(InfraError::ApiCliNotInitialized)?
            .send_signed_request(
                &self.client,
                RequestMethod::Post,
                serde_json::to_string(&orders)?,
                OKX_BASE_URL,
                OKX_TRADE_BATCH_ORDERS,
            )
            .await?;

        let responds = res.into_batch_vec()?;
        if responds.len() != order_params.len() {
            return Err(InfraError::ApiCliError(format!(
                "OKX batch place returned {} result(s) for {} order(s)",
                responds.len(),
                order_params.len()
            )));
        }

        let data: Vec<OrderAckData> = responds.into_iter().map(OrderAckData::from).collect();

        Ok(data)
    }

    async fn _cancel_order(
        &self,
        inst: &str,
        order_id: Option<&str>,
        cli_order_id: Option<&str>,
    ) -> InfraResult<OrderAckData> {
        if order_id.is_none() && cli_order_id.is_none() {
            return Err(InfraError::ApiCliError(
                "OKX cancel_order requires order_id or cli_order_id".into(),
            ));
        }

        let mut body = json!({ "instId": cli_perp_to_okx_inst(inst) });
        if let Some(order_id) = order_id {
            body["ordId"] = json!(order_id);
        }
        if let Some(cli_order_id) = cli_order_id {
            body["clOrdId"] = json!(cli_order_id);
        }

        let res: RestResOkx<RestOrderAckOkx> = self
            .api_key
            .as_ref()
            .ok_or(InfraError::ApiCliNotInitialized)?
            .send_signed_request(
                &self.client,
                RequestMethod::Post,
                body.to_string(),
                OKX_BASE_URL,
                OKX_TRADE_CANCEL_ORDER,
            )
            .await?;

        let data = res
            .into_vec()?
            .into_iter()
            .map(RestOrderAckOkx::into_cancel_ack)
            .next()
            .ok_or(InfraError::ApiCliError(
                "No OKX cancel ack data returned".into(),
            ))?;

        Ok(data)
    }

    async fn _cancel_orders(
        &self,
        cancel_params: Vec<CancelOrderParams>,
    ) -> InfraResult<Vec<OrderAckData>> {
        if cancel_params.is_empty() {
            return Ok(Vec::new());
        }
        if cancel_params.len() > OKX_BATCH_ORDER_LIMIT {
            return Err(InfraError::ApiCliError(format!(
                "OKX batch cancel supports at most {OKX_BATCH_ORDER_LIMIT} orders"
            )));
        }

        let orders = cancel_params
            .iter()
            .map(RestBatchCancelOrderParamsOkx::try_from)
            .collect::<InfraResult<Vec<_>>>()?;
        let res: RestResOkx<RestOrderAckOkx> = self
            .api_key
            .as_ref()
            .ok_or(InfraError::ApiCliNotInitialized)?
            .send_signed_request(
                &self.client,
                RequestMethod::Post,
                serde_json::to_string(&orders)?,
                OKX_BASE_URL,
                OKX_TRADE_CANCEL_BATCH_ORDERS,
            )
            .await?;

        let responds = res.into_batch_vec()?;
        if responds.len() != cancel_params.len() {
            return Err(InfraError::ApiCliError(format!(
                "OKX batch cancel returned {} result(s) for {} order(s)",
                responds.len(),
                cancel_params.len()
            )));
        }

        let data: Vec<OrderAckData> = responds
            .into_iter()
            .map(RestOrderAckOkx::into_cancel_ack)
            .collect();

        Ok(data)
    }

    async fn _get_balance(&self, assets: Option<&[String]>) -> InfraResult<Vec<BalanceData>> {
        let body = match assets {
            Some(ccys) if !ccys.is_empty() => {
                let okx_ccys: Vec<String> = ccys.iter().map(|s| cli_perp_to_okx_inst(s)).collect();
                json!({ "ccy": okx_ccys.join(",") }).to_string()
            },
            _ => "{}".into(),
        };

        let res: RestResOkx<RestAccountBalOkx> = self
            .api_key
            .as_ref()
            .ok_or(InfraError::ApiCliNotInitialized)?
            .send_signed_request(
                &self.client,
                RequestMethod::Get,
                body,
                OKX_BASE_URL,
                OKX_ACCOUNT_BALANCE,
            )
            .await?;

        let data: Vec<BalanceData> = res
            .into_vec()?
            .into_iter()
            .flat_map(|account| account.details)
            .map(BalanceData::from)
            .collect();

        Ok(data)
    }

    async fn _get_positions(&self, insts: Option<&[String]>) -> InfraResult<Vec<PositionData>> {
        let data: Vec<PositionData> = self
            .get_positions_raw(insts)
            .await?
            .into_iter()
            .map(PositionData::from)
            .collect();

        Ok(data)
    }

    async fn _get_open_orders(
        &self,
        inst: &str,
        limit: Option<u32>,
    ) -> InfraResult<Vec<OrderDetailData>> {
        if limit == Some(0) {
            return Ok(Vec::new());
        }

        let page_limit = limit
            .unwrap_or(OPEN_ORDERS_PAGE_LIMIT)
            .min(OPEN_ORDERS_PAGE_LIMIT);
        let mut data = Vec::new();
        let mut after = None;

        loop {
            let req = OkxOpenOrdersReq {
                inst_id: Some(cli_perp_to_okx_inst(inst)),
                after: after.clone(),
                limit: Some(page_limit),
                ..Default::default()
            };
            let page = self.get_open_orders_raw(req).await?;
            let page_len = page.len();
            let next_after = page.last().map(|order| order.ordId.clone());
            data.extend(page.into_iter().map(OrderDetailData::from));

            if let Some(limit) = limit
                && data.len() >= limit as usize
            {
                data.truncate(limit as usize);
                break;
            }
            if page_len < page_limit as usize {
                break;
            }
            if next_after == after {
                return Err(InfraError::ApiCliError(
                    "OKX open-order cursor did not advance".into(),
                ));
            }

            after = next_after;
        }

        Ok(data)
    }

    async fn _get_order(&self, inst: &str, order_id: &str) -> InfraResult<OrderDetailData> {
        let data = self
            .get_order_raw(OkxOrderReq {
                inst_id: cli_perp_to_okx_inst(inst),
                ord_id: Some(order_id.into()),
                cl_ord_id: None,
            })
            .await
            .map(OrderDetailData::from)?;

        Ok(data)
    }

    async fn _get_order_history(
        &self,
        inst: &str,
        inst_type: Option<InstrumentType>,
        start_time_us: Option<u64>,
        end_time_us: Option<u64>,
        limit: Option<u32>,
    ) -> InfraResult<Vec<OrderDetailData>> {
        let inst_type = okx_order_history_inst_type(inst_type)?;

        let raw = self
            .get_order_history_raw(OkxOrderHistoryReq {
                inst_type: inst_type.into(),
                inst_id: Some(cli_perp_to_okx_inst(inst)),
                begin: start_time_us.map(micros_to_millis),
                end: end_time_us.map(micros_to_millis),
                limit,
                ..Default::default()
            })
            .await?;

        let data = raw.into_iter().map(OrderDetailData::from).collect();

        Ok(data)
    }

    fn _get_public_connect_msg(&self, channel: &WsChannel) -> InfraResult<String> {
        let url = match channel {
            WsChannel::Trades(Some(trades_param)) => match trades_param {
                TradesParam::AggTrades => OKX_WS_PUB,
                TradesParam::AllTrades => OKX_WS_BUS,
            },
            WsChannel::Candles(_) => OKX_WS_BUS,
            WsChannel::Lob(_) | WsChannel::Trades(None) => OKX_WS_PUB,
            WsChannel::Other(s) if s == "instruments" || s == "funding-rate" => OKX_WS_BUS,
            WsChannel::Other(s) if s == OKX_WS_ADL_WARNING => OKX_WS_PUB,
            _ => return Err(InfraError::Unimplemented),
        };

        Ok(url.into())
    }

    fn _get_public_sub_msg(
        &self,
        ws_channel: &WsChannel,
        insts: Option<&[String]>,
    ) -> InfraResult<String> {
        match ws_channel {
            WsChannel::Candles(channel) => self._ws_subscribe_candle(channel, insts),
            WsChannel::Trades(trades_param) => self._ws_subscribe_trades(trades_param, insts),
            WsChannel::Lob(lob_param) => self._ws_subscribe_lob(lob_param, insts),
            WsChannel::Other(channel) if channel == OKX_WS_ADL_WARNING => {
                Ok(ws_subscribe_adl_warning_msg_okx(insts))
            },
            _ => Err(InfraError::Unimplemented),
        }
    }

    fn _ws_subscribe_candle(
        &self,
        candle_param: &Option<CandleParam>,
        insts: Option<&[String]>,
    ) -> InfraResult<String> {
        let interval = candle_param
            .as_ref()
            .map(okx_candle_interval)
            .unwrap_or("1m");

        let channel = format!("candle{}", interval);

        Ok(ws_subscribe_msg_okx(&channel, insts))
    }

    fn _ws_subscribe_lob(
        &self,
        lob_param: &Option<LobParam>,
        insts: Option<&[String]>,
    ) -> InfraResult<String> {
        let channel = match lob_param {
            None => "books",
            Some(LobParam::Bbo { frequency }) => match frequency {
                None | Some(LobFrequency::Realtime) | Some(LobFrequency::Ms10) => "bbo-tbt",
                Some(freq) => {
                    return Err(InfraError::ApiCliError(format!(
                        "OKX bbo-tbt does not support requested frequency: {:?}",
                        freq
                    )));
                },
            },
            Some(LobParam::Snapshot { depth, frequency }) => match (depth, frequency) {
                (None | Some(5), None | Some(LobFrequency::Ms100)) => "books5",
                _ => {
                    return Err(InfraError::ApiCliError(format!(
                        "OKX snapshot LOB supports only books5: depth={:?}, frequency={:?}",
                        depth, frequency
                    )));
                },
            },
            Some(LobParam::Incremental { depth, frequency }) => match (depth, frequency) {
                (None | Some(400), None | Some(LobFrequency::Ms100)) => "books",
                (None | Some(400), Some(LobFrequency::Realtime) | Some(LobFrequency::Ms10)) => {
                    "books-l2-tbt"
                },
                (Some(50), None | Some(LobFrequency::Realtime) | Some(LobFrequency::Ms10)) => {
                    "books50-l2-tbt"
                },
                _ => {
                    return Err(InfraError::ApiCliError(format!(
                        "Unsupported OKX incremental LOB request: depth={:?}, frequency={:?}",
                        depth, frequency
                    )));
                },
            },
        };

        Ok(ws_subscribe_msg_okx(channel, insts))
    }

    fn _ws_subscribe_trades(
        &self,
        trades_param: &Option<TradesParam>,
        insts: Option<&[String]>,
    ) -> InfraResult<String> {
        let channel = match trades_param {
            Some(TradesParam::AggTrades) | None => "trades",
            Some(TradesParam::AllTrades) => "trades-all",
        };

        Ok(ws_subscribe_msg_okx(channel, insts))
    }

    fn _get_private_sub_msg(&self, channel: &WsChannel) -> InfraResult<String> {
        let args = match channel {
            WsChannel::AccountOrders => {
                vec![json!({
                    "channel": "orders",
                    "instType": "ANY",
                })]
            },
            WsChannel::AccountPositions => {
                vec![json!({
                    "channel": "positions",
                    "instType": "ANY",
                })]
            },
            WsChannel::AccountBalAndPos => {
                vec![json!({
                    "channel": "balance_and_position",
                })]
            },
            _ => return Err(InfraError::Unimplemented),
        };

        let msg = json!({
            "op": "subscribe",
            "args": args
        });

        Ok(msg.to_string())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    #[tokio::test]
    async fn rejects_spot_mark_price_request() {
        let cli = OkxCli::default();

        assert!(matches!(
            cli.get_mark_prices_raw(Some(InstrumentType::Spot)).await,
            Err(InfraError::ApiCliError(_))
        ));
    }

    #[test]
    fn websocket_urls_use_the_default_tls_port() {
        for url in [OKX_WS_PUB, OKX_WS_PRI, OKX_WS_BUS] {
            assert!(url.starts_with("wss://ws.okx.com/ws/v5/"), "{url}");
        }
    }

    #[test]
    fn builds_okx_adl_warning_connect_and_subscribe_messages() {
        let cli = OkxCli::default();
        let channel = WsChannel::Other(OKX_WS_ADL_WARNING.to_string());
        let insts = vec!["BTC_USDT_PERP".to_string()];

        assert_eq!(cli._get_public_connect_msg(&channel).unwrap(), OKX_WS_PUB);

        let all: Value =
            serde_json::from_str(&cli._get_public_sub_msg(&channel, None).unwrap()).unwrap();
        assert_eq!(all["op"], "subscribe");
        assert_eq!(all["args"][0]["channel"], "adl-warning");
        assert_eq!(all["args"][0]["instType"], "SWAP");
        assert!(all["args"][0].get("instFamily").is_none());

        let family: Value =
            serde_json::from_str(&cli._get_public_sub_msg(&channel, Some(&insts)).unwrap())
                .unwrap();
        assert_eq!(family["args"][0]["instFamily"], "BTC-USDT");
    }

    #[test]
    fn builds_okx_lob_subscribe_channels() {
        let cli = OkxCli::default();
        let insts = vec!["BTC_USDT_PERP".to_string()];
        let cases = [
            (
                WsChannel::Lob(Some(LobParam::Bbo {
                    frequency: Some(LobFrequency::Ms10),
                })),
                "bbo-tbt",
            ),
            (
                WsChannel::Lob(Some(LobParam::Snapshot {
                    depth: Some(5),
                    frequency: Some(LobFrequency::Ms100),
                })),
                "books5",
            ),
            (
                WsChannel::Lob(Some(LobParam::Incremental {
                    depth: Some(400),
                    frequency: Some(LobFrequency::Ms100),
                })),
                "books",
            ),
            (
                WsChannel::Lob(Some(LobParam::Incremental {
                    depth: Some(50),
                    frequency: Some(LobFrequency::Ms10),
                })),
                "books50-l2-tbt",
            ),
            (
                WsChannel::Lob(Some(LobParam::Incremental {
                    depth: Some(400),
                    frequency: Some(LobFrequency::Ms10),
                })),
                "books-l2-tbt",
            ),
        ];

        for (channel, expected) in cases {
            let msg = cli._get_public_sub_msg(&channel, Some(&insts)).unwrap();
            let value: Value = serde_json::from_str(&msg).unwrap();

            assert_eq!(value["op"], "subscribe");
            assert_eq!(value["args"][0]["channel"], expected);
            assert_eq!(value["args"][0]["instId"], "BTC-USDT-SWAP");
        }
    }

    #[test]
    fn builds_okx_trade_connect_and_subscribe_messages() {
        let cli = OkxCli::default();
        let insts = vec!["BTC_USDT_PERP".to_string()];
        let cases = [
            (TradesParam::AggTrades, OKX_WS_PUB, "trades"),
            (TradesParam::AllTrades, OKX_WS_BUS, "trades-all"),
        ];

        for (param, expected_url, expected_channel) in cases {
            let channel = WsChannel::Trades(Some(param));
            assert_eq!(cli._get_public_connect_msg(&channel).unwrap(), expected_url);

            let msg = cli._get_public_sub_msg(&channel, Some(&insts)).unwrap();
            let value: Value = serde_json::from_str(&msg).unwrap();

            assert_eq!(value["op"], "subscribe");
            assert_eq!(value["args"][0]["channel"], expected_channel);
            assert_eq!(value["args"][0]["instId"], "BTC-USDT-SWAP");
        }
    }

    #[test]
    fn builds_okx_candle_connect_and_subscribe_messages() {
        let cli = OkxCli::default();
        let insts = vec!["BTC_USDT_PERP".to_string()];

        assert_eq!(
            cli._get_public_connect_msg(&WsChannel::Candles(Some(CandleParam::OneHour)))
                .unwrap(),
            OKX_WS_BUS
        );

        let cases = [
            (None, "candle1m"),
            (Some(CandleParam::OneHour), "candle1H"),
            (Some(CandleParam::OneDay), "candle1Dutc"),
        ];

        for (interval, expected_channel) in cases {
            let msg = cli
                ._get_public_sub_msg(&WsChannel::Candles(interval), Some(&insts))
                .unwrap();
            let value: Value = serde_json::from_str(&msg).unwrap();

            assert_eq!(value["args"][0]["channel"], expected_channel);
            assert_eq!(value["args"][0]["instId"], "BTC-USDT-SWAP");
        }
    }

    #[test]
    fn rejects_unsupported_okx_lob_subscribe_requests() {
        let cli = OkxCli::default();

        let err = cli
            ._get_public_sub_msg(
                &WsChannel::Lob(Some(LobParam::Snapshot {
                    depth: Some(20),
                    frequency: None,
                })),
                None,
            )
            .unwrap_err();

        assert!(matches!(err, InfraError::ApiCliError(_)));
    }
}
